"""Independent swept-ring reference and unchanged original OCCT GProp referee.
argv: artifact directory, then baseline|candidate.
The reference uses only the constants below, NumPy and SciPy; it never evaluates kernel output.
Planar paths have a closed form: the transported frame keeps the path normal and its plane.
The spatial path integrates the rotation-minimizing frame as an ODE; its closing angle is taken
out in proportion to the path parameter, the rule the published solid sweep already uses.
Position and normal checks are dense samples, not whole-surface proofs."""
import hashlib,json,math,platform,sys
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path
import numpy as np
import OCP,scipy
from numpy.polynomial.legendre import leggauss
from scipy.integrate import quad,solve_ivp
from scipy.interpolate import BSpline
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID,TopAbs_EDGE,TopAbs_REVERSED
from OCP.TopExp import TopExp_Explorer,TopExp
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepTools import BRepTools
from OCP.gp import gp_Pnt,gp_Vec,gp_Dir,gp_Ax2,gp_Circ,gp_Elips
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge,BRepBuilderAPI_MakeWire
from OCP.BRepAdaptor import BRepAdaptor_CompCurve
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell
from OCP.Geom import Geom_BezierCurve,Geom_BSplineCurve
from OCP.GC import GC_MakeArcOfCircle
from OCP.TColgp import TColgp_Array1OfPnt
from OCP.TColStd import TColStd_Array1OfReal,TColStd_Array1OfInteger

AREA=1e-7;POSITION=1e-6;NATIVE_POSITION=1e-9;NORMAL=1e-5
Z=np.array([0.,0.,1.]);H=math.sqrt(.5)
RADII=np.array([6.,5.2,4.6,5.,5.8,6.2,5.6,4.8,4.4,5.4]);HEIGHTS=np.array([0.,.5,1.,.3,-.4,-.2,.6,.9,0.,-.5])
POSE=np.array([[2.,2.,-1.],[-1.,2.,2.],[2.,-1.,2.]])/3;OFFSET=np.array([2.7,-1.3,.8])
def bernstein(c,t):
 """Value and derivative of a Bernstein polynomial with rows c, by de Casteljau."""
 c=np.asarray(c,float);t=np.asarray(t,float)[...,None];n=len(c)-1
 if n==0:return c[0]+0*t,0*c[0]+0*t
 b=[c[i]+0*t for i in range(n+1)]
 while len(b)>2:b=[(1-t)*x+t*y for x,y in zip(b,b[1:])]
 return (1-t)*b[0]+t*b[1],n*(b[1]-b[0])
def conic(p,w,t):
 h=np.c_[np.asarray(p,float)*np.asarray(w)[:,None],w];x,d=bernstein(h,t);W,D=x[...,-1:],d[...,-1:]
 return x[...,:-1]/W,(d[...,:-1]*W-x[...,:-1]*D)/W**2
def profile(name,u):
 if name=='bend':return bernstein([(-.3,-.2),(-.1,.3),(.1,-.3),(.3,.2)],u)
 return conic([(0,0),(0,.5),(.5,.5)],[1,H,1],u)
def rounded(a=6.,b=4.,r=1.5):
 """Pieces of the rounded rectangle: controls, weights and parameter span."""
 P=lambda *x:np.array(x+(0.,));C=[P(a,b),P(-a,b),P(-a,-b),P(a,-b)];D=[P(0.,1.),P(-1.,0.),P(0.,-1.),P(1.,0.)]
 start=at=P(a,0.);out=[]
 for k in range(4):
  stop=C[k]-D[k]*r;out.append(((at,(at+stop)/2,stop),(1,1,1),np.linalg.norm(stop-at)));at=C[k]+D[(k+1)%4]*r
  out.append(((stop,C[k],at),(1,H,1),math.sqrt(2)*r))
 return out+[((at,(at+start)/2,start),(1,1,1),np.linalg.norm(start-at))]
class Path3:
 """P, P', P'' over t in [0,1], one turn anticlockwise."""
 def __init__(self,name):
  self.name=name;self.breaks=np.linspace(0,1,5)
  if name in('spline','spatial'):
   a=2*np.pi*np.arange(10)/10;c=np.c_[1.2*RADII*np.cos(a),RADII*np.sin(a),HEIGHTS if name=='spatial' else 0*a]
   self.controls=np.r_[c,c[:3]];self.s=BSpline((np.arange(17)-3)/10,self.controls,3);self.breaks=np.arange(11)/10
  if name=='rounded':
   self.pieces=rounded();self.breaks=np.r_[0.,np.cumsum([p[2] for p in self.pieces])];self.total=self.breaks[-1];self.breaks/=self.total
 def __call__(self,t,piece=None):
  t=np.asarray(t,float)
  if self.name in('circle','ellipse'):
   a,b=(6.,6.) if self.name=='circle' else (6.,4.);w=2*np.pi;c,s=np.cos(w*t),np.sin(w*t);o=0*t
   return tuple(np.stack(x,-1) for x in ((a*c,b*s,o),(-w*a*s,w*b*c,o),(-w*w*a*c,-w*w*b*s,o)))
  if self.name!='rounded':return self.s(t),self.s.derivative()(t),self.s.derivative(2)(t)
  k=np.clip(np.searchsorted(self.breaks,t,'right')-1,0,len(self.pieces)-1) if piece is None else np.full(t.shape,piece)
  out=[np.zeros(t.shape+(3,)) for _ in range(3)]
  for i in np.unique(k):
   m=k==i;p,w,span=self.pieces[i];w=np.array(w,float);x=(t[m]-self.breaks[i])*self.total/span;g=self.total/span
   h=np.c_[np.array(p)*w[:,None],w];n,d=bernstein(h,x);dd=2*(h[2]-2*h[1]+h[0]);W,D,E=n[:,3:],d[:,3:],dd[3:]
   q=n[:,:3]/W;q1=(d[:,:3]-q*D)/W;q2=(dd[:3]-2*q1*D-q*E)/W
   for o,v in zip(out,(q,q1*g,q2*g*g)):o[m]=v
  return tuple(out)
def unit(a):return a/np.linalg.norm(a,axis=-1,keepdims=True)
class Sweep:
 """S(u,t), S_u, S_t over the part [a,b] of the travelled path, before scale and pose."""
 def __init__(self,row,a=0.,b=1.):
  self.path=Path3(row['path']);self.row=row;self.a,self.b=a,b;self.closing=0.;self.rev=row['reverse'];self.x=None
  k=self.path.breaks;k=1-k[::-1] if self.rev else k;self.breaks=np.unique(np.r_[a,k[(k>a+1e-12)&(k<b-1e-12)],b])
  if row['path']=='spatial':
   def rate(t,x):
    _,d,dd=self.travel(np.array(t));s=np.linalg.norm(d);T=d/s;return -(x@(dd-T*(T@dd))/s)*T
   T=unit(self.travel(np.array(a))[1]);x=unit(Z-T*(Z@T));self.x=[]
   for lo,hi in zip(self.breaks,self.breaks[1:]):
    r=solve_ivp(rate,(lo,hi),x,'DOP853',rtol=1e-13,atol=1e-14,max_step=.004,dense_output=True);assert r.success;self.x.append(r.sol);x=r.y[:,-1]
   x0=self.x[0](a);self.angle=math.atan2(np.cross(x0,x)@T,x0@x)
   if (a,b)==(0.,1.):self.closing=self.angle
 def travel(self,t,piece=None):
  if not self.rev:return self.path(t,piece)
  n=len(self.path.breaks)-2;p,d,dd=self.path(1-np.asarray(t),None if piece is None else n-piece);return p,-d,dd
 def __call__(self,u,t,piece=None):
  u,t=np.broadcast_arrays(np.asarray(u,float),np.asarray(t,float))
  P,d,dd=self.travel(t,piece);speed=np.linalg.norm(d,axis=-1,keepdims=True);T=d/speed;dT=(dd-T*np.sum(T*dd,-1,keepdims=True))/speed
  if self.x is None:x=np.broadcast_to(Z,P.shape)
  else:
   k=np.clip(np.searchsorted(self.breaks,t,'right')-1,0,len(self.x)-1);x=np.zeros(P.shape)
   for i in np.unique(k):x[k==i]=self.x[i](t[k==i]).T
  y=np.cross(T,x);dx=-T*np.sum(x*dT,-1,keepdims=True);dy=-T*np.sum(y*dT,-1,keepdims=True)
  f,df=bernstein(np.array(self.row['twist'])[:,None],t);g,dg=bernstein(np.array(self.row['law'])[:,None],t)
  f=f-self.closing*t[...,None];df=df-self.closing;c,s=np.cos(f),np.sin(f)
  X=x*c+y*s;Y=y*c-x*s;DX=dx*c+dy*s+df*Y;DY=dy*c-dx*s-df*X
  q,dq=profile(self.row['profile'],u);A=lambda a,b,q:a*q[...,:1]+b*q[...,1:2]
  return P+g*A(X,Y,q),g*A(X,Y,dq),d+dg*A(X,Y,q)+g*A(DX,DY,q)
 def area(self,n):
  x,w=leggauss(n);x=(x+1)/2;total=0.
  for i,(lo,hi) in enumerate(zip(self.breaks,self.breaks[1:])):
   for j in range(4):
    a=lo+(hi-lo)*j/4;h=(hi-lo)/4;piece=None
    if self.path.name=='rounded':
     m=a+h/2;m=1-m if self.rev else m;piece=int(np.searchsorted(self.path.breaks,m,'right')-1);piece=len(self.path.breaks)-2-piece if self.rev else piece
    _,su,sv=self(x[:,None],a+h*x[None,:],piece);total+=h/4*float(np.sum(w[:,None]*w[None,:]*np.linalg.norm(np.cross(su,sv),axis=-1)))
  return total
def key(r):return (r['path'],r['profile'],tuple(r['twist']),tuple(r['law']),r['reverse'],tuple(r['part']))
@lru_cache(None)
def sweep(k):return Sweep(dict(path=k[0],profile=k[1],twist=k[2],law=k[3],reverse=k[4]),*k[5])
def reference(k):
 s=sweep(k);a,b=s.area(24),s.area(40);h=1e-6;worst=0.
 for u in (.13,.52,.87):
  for f in (.0713,.4321,.9107):
   t=s.a+(s.b-s.a)*f;_,su,sv=s(u,t);worst=max(worst,np.abs(su-(s(u+h,t)[0]-s(u-h,t)[0])/(2*h)).max(),np.abs(sv-(s(u,t+h)[0]-s(u,t-h)[0])/(2*h)).max())
 r=dict(area=b,gauss_convergence=abs(a/b-1),derivative_check=float(worst))
 if k[0]=='circle' and k[5]==(0.,1.): # Pappus: exact turn, one ordinary integral
  side=-1. if k[4] else 1.
  exact=2*np.pi*quad(lambda u:(6+side*profile(k[1],u)[0][1])*np.linalg.norm(profile(k[1],u)[1]),0,1,epsabs=1e-13,epsrel=1e-13)[0]
  r['pappus_agreement']=abs(b/exact-1)
 if s.x is not None:r['transport_angle']=s.angle
 if k[5]==(0.,1.):
  u=np.linspace(0,1,33);p0,a0,b0=s(u,np.zeros(33));p1,a1,b1=s(u,np.ones(33));r['closure']=float(np.abs(p0-p1).max());r['closure_normal']=float(np.abs(unit(np.cross(a0,b0))-unit(np.cross(a1,b1))).max())
 return r
def place(p,row,point=True):
 p=p*row['scale'] if point else p
 return (p@POSE+(OFFSET if point else 0.)) if row['pose'] else p
def entities(s,kind):
 ex=TopExp_Explorer(s,kind);values=[]
 while ex.More():values.append(ex.Current());ex.Next()
 return values
def examine(path,row):
 """Raises on the first unmet requirement; returns measurements otherwise."""
 r=STEPControl_Reader();assert r.ReadFile(str(path))==IFSelect_RetDone,'STEP read failed';r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0,'no STEP root transferred'
 shape=r.OneShape();assert not shape.IsNull(),'null shape';assert BRepCheck_Analyzer(shape).IsValid(),'invalid shape'
 faces=entities(shape,TopAbs_FACE);assert len(faces)==1 and not entities(shape,TopAbs_SOLID),f'{len(faces)} faces'
 face=TopoDS.Face_s(faces[0]);edges=[TopoDS.Edge_s(e) for e in entities(face,TopAbs_EDGE)];edges=[e for e in edges if not BRep_Tool.IsClosed_s(e,face)]
 rings=sum(TopExp.FirstVertex_s(e).IsSame(TopExp.LastVertex_s(e)) for e in edges);want=(2,2) if row['kind'] in('target','revolved') else (4,0)
 assert (len(edges),rings)==want,f'{len(edges)} physical edges, {rings} of them closed'
 props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-12,False);result=dict(occt_area=props.Mass())
 surf=BRep_Tool.Surface_s(face);u0,u1,v0,v1=BRepTools.UVBounds_s(face);flip=-1. if face.Orientation()==TopAbs_REVERSED else 1.
 g=np.arange(65)/64;P=np.zeros((65,65,3));N=np.zeros((65,65,3));p,a,b=gp_Pnt(),gp_Vec(),gp_Vec()
 for i in range(65):
  for j in range(65):
   surf.D1(float(u0+(u1-u0)*g[i]),float(v0+(v1-v0)*g[j]),p,a,b);n=a.Crossed(b);P[i,j]=p.X(),p.Y(),p.Z();N[i,j]=n.X(),n.Y(),n.Z()
 return result,P,flip*unit(N),surf.IsUClosed() and not surf.IsVClosed()
def examine_rounded(path,row):
 """A rounded ring may use one face or several: original OCCT area, two closed rims, and every
 sample's exact height and signed distance from the rounded rectangle, held to the profile."""
 r=STEPControl_Reader();assert r.ReadFile(str(path))==IFSelect_RetDone,'STEP read failed';r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0,'no STEP root transferred'
 shape=r.OneShape();assert not shape.IsNull() and BRepCheck_Analyzer(shape).IsValid(),'invalid shape';assert not entities(shape,TopAbs_SOLID),'solid'
 faces=[TopoDS.Face_s(f) for f in entities(shape,TopAbs_FACE)];uses=[]
 for f in faces:
  for e in entities(f,TopAbs_EDGE):
   e=TopoDS.Edge_s(e)
   if BRep_Tool.IsClosed_s(e,f):continue
   for x in uses:
    if x[0].IsSame(e):x[1]+=1;break
   else:uses.append([e,1])
 assert all(n<3 for _,n in uses),'nonmanifold edge';ends=[(TopExp.FirstVertex_s(e),TopExp.LastVertex_s(e)) for e,n in uses if n==1];rims=0
 while ends:
  start,at=ends.pop();rims+=1
  while not at.IsSame(start):
   i=next((i for i,x in enumerate(ends) if x[0].IsSame(at) or x[1].IsSame(at)),None);assert i is not None,'open rim';x=ends.pop(i);at=x[1] if x[0].IsSame(at) else x[0]
 assert rims==2,f'{rims} rims'
 props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-12,False);side=-1. if row['reverse'] else 1.;points=[];p=gp_Pnt()
 for f in faces:
  s=BRep_Tool.Surface_s(f);u0,u1,v0,v1=BRepTools.UVBounds_s(f)
  for i in range(65):
   for j in range(65):s.D0(float(u0+(u1-u0)*i/64),float(v0+(v1-v0)*j/64),p);points.append((p.X(),p.Y(),p.Z()))
 q=(np.array(points)-(OFFSET if row['pose'] else 0.))@(POSE.T if row['pose'] else np.eye(3))/row['scale'];d=np.abs(q[:,:2])-np.array([4.5,2.5]);assert np.isfinite(q).all()
 y=side*(np.linalg.norm(np.maximum(d,0),axis=1)+np.minimum(d.max(1),0)-1.5);z=q[:,2];grid=np.linspace(0,1,2001);c=profile(row['profile'],grid)[0];worst=0.
 for a in np.array_split(np.c_[z,y],64):
  u=grid[np.argmin(((a[:,None]-c[None])**2).sum(-1),1)]
  for _ in range(8):x,dx=profile(row['profile'],u);u=np.clip(u-((x-a)*dx).sum(-1)/(dx*dx).sum(-1),0,1)
  worst=max(worst,float(np.linalg.norm(profile(row['profile'],u)[0]-a,axis=1).max()))
 return dict(faces=len(faces),occt_area=props.Mass(),position_error=worst*row['scale'])
def expected(row,across=False):
 """Reference samples; either chart direction may follow the path."""
 s=sweep(key(row));u,t=np.meshgrid(np.arange(65)/64,s.a+(s.b-s.a)*np.arange(65)/64,indexing='ij')
 p,su,sv=s(u,t);p,n=place(p,row),place(unit(np.cross(su,sv)),row,False)
 return (p.swapaxes(0,1),n.swapaxes(0,1)) if across else (p,n)
def judge(out,row,area):
 want=area*row['scale']**2;results=[]
 for schema in ('Ap214','Ap242'):
  e=dict(stem=row['stem'],kind=row['kind'],path=row['path'],schema=schema,accepted=False,expected_area=want);results.append(e)
  if not row['accepted']:e['failure']='native refusal: '+row['error'];continue
  try:
   assert row['problems']==0,'native topology check'
   whole_rounded=row['kind']=='target' and row['path']=='rounded';file=out/f"{row['stem']}-{schema}.step"
   if whole_rounded:m=examine_rounded(file,row)
   else:m,P,N,across=examine(file,row)
   e.update(m)
   e.update(native_relative_area_error=abs(row['native_area']/want-1),occt_relative_area_error=abs(m['occt_area']/want-1))
   if whole_rounded:pass
   elif row['kind']=='revolved': # another chart: hold every sample to its own circle and height
    side=-1. if row['reverse'] else 1.;q=(P-(OFFSET if row['pose'] else 0.))@(POSE.T if row['pose'] else np.eye(3))/row['scale']
    c=profile(row['profile'],np.arange(65)/64)[0];got=np.stack([q[...,2],side*(np.hypot(q[...,0],q[...,1])-6)],-1)
    e['position_error']=min(float(np.abs(x-c[:,None]).max()) for x in (got,got.swapaxes(0,1)))*row['scale']
   else:
    p,n=expected(row,across);native=np.array(json.loads((out/f"{row['stem']}.samples.json").read_text())).reshape(65,65,3)
    e.update(position_error=float(np.linalg.norm(P-p,axis=-1).max()),native_position_error=float(np.linalg.norm(native-p,axis=-1).max()),normal_error=float(np.linalg.norm(N-n,axis=-1).max()))
    assert e['native_position_error']<NATIVE_POSITION,'native position budget'
    assert e['normal_error']<NORMAL,'normal budget'
   assert row['exchange_error'] is None,'native exchange: '+str(row['exchange_error'])
   assert max(e['native_relative_area_error'],e['occt_relative_area_error'])<AREA,'area budget'
   assert e['position_error']<POSITION,'position budget'
   e['accepted']=True
  except Exception as x:e['failure']=repr(x)
 return results
def pipe(k):return pipe_shape(k)[0]
def pipe_shape(k):
 """Original OCCT builds the same planar ring itself; description only, no budget."""
 name,prof,rev=k;P=lambda p:gp_Pnt(*map(float,p));path=Path3(name);wire=BRepBuilderAPI_MakeWire();s=None;r=dict(path=name,profile=prof,reverse=rev)
 try:
  ax=gp_Ax2(gp_Pnt(0,0,0),gp_Dir(0,0,1),gp_Dir(1,0,0))
  if name=='circle':wire.Add(BRepBuilderAPI_MakeEdge(gp_Circ(ax,6.)).Edge())
  elif name=='ellipse':wire.Add(BRepBuilderAPI_MakeEdge(gp_Elips(ax,6.,4.)).Edge())
  elif name=='rounded':
   for p,w,_ in path.pieces:
    if w[1]==1:wire.Add(BRepBuilderAPI_MakeEdge(P(p[0]),P(p[2])).Edge())
    else:
     centre=p[0]+p[2]-p[1];middle=centre+unit(p[1]-centre)*1.5;wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(P(p[0]),P(middle),P(p[2])).Value()).Edge())
  else:
   c=TColgp_Array1OfPnt(1,10);[c.SetValue(i+1,P(path.controls[i])) for i in range(10)];k_=TColStd_Array1OfReal(1,11);m=TColStd_Array1OfInteger(1,11)
   for i in range(11):k_.SetValue(i+1,i/10);m.SetValue(i+1,1)
   wire.Add(BRepBuilderAPI_MakeEdge(Geom_BSplineCurve(c,k_,m,3,True)).Edge())
  spine=wire.Wire() # the profile stands where the spine starts; a plain planar ring is the same from any start
  a=BRepAdaptor_CompCurve(spine);p,d=gp_Pnt(),gp_Vec();a.D1(a.FirstParameter(),p,d);at=np.array([p.X(),p.Y(),p.Z()]);T=unit(np.array([d.X(),d.Y(),d.Z()]))
  outward=np.cross(T,Z)*(-1. if rev else 1.)
  poles=[(-.3,-.2),(-.1,.3),(.1,-.3),(.3,.2)] if prof=='bend' else [(0,0),(0,.5),(.5,.5)]
  q=TColgp_Array1OfPnt(1,len(poles));[q.SetValue(i+1,P(at+Z*x+outward*y)) for i,(x,y) in enumerate(poles)]
  if prof=='bend':b=Geom_BezierCurve(q)
  else:
   w=TColStd_Array1OfReal(1,3);[w.SetValue(i+1,v) for i,v in enumerate((1.,H,1.))];b=Geom_BezierCurve(q,w)
  shell=BRepOffsetAPI_MakePipeShell(spine);shell.SetMode(gp_Dir(0,0,1));shell.SetTolerance(1e-7,1e-7,1e-7);shell.Add(BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(b).Edge()).Wire());shell.Build()
  assert shell.IsDone(),'not done';s=shell.Shape();g=GProp_GProps();BRepGProp.SurfaceProperties_s(s,g,1e-12,False)
  r.update(built=True,valid=BRepCheck_Analyzer(s).IsValid(),faces=len(entities(s,TopAbs_FACE)),relative_area_error=abs(g.Mass()/sweep((name,prof,(0.,),(1.,),rev,(0.,1.))).area(40)-1))
 except Exception as x:r.update(built=False,failure=repr(x))
 return r,s
def main():
 out=Path(sys.argv[1]);phase=sys.argv[2];assert phase in('baseline','candidate')
 sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
 assert OCP.__version__=='7.7.2.0' and scipy.__version__=='1.13.1' and sha(OCP.__file__)=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355'
 rows=json.loads((out/'cases.json').read_text());kinds=[r['kind'] for r in rows];assert len({r['stem'] for r in rows})==len(rows)
 assert {k:kinds.count(k) for k in ('target','part','kinked','revolved','refuse','open-question')}=={'target':44,'part':144,'kinked':8,'revolved':8,'refuse':4,'open-question':2}
 manifest={p.name:sha(p) for p in sorted(out.iterdir()) if p.suffix in('.step','.x_t') or p.name.endswith('.samples.json') or p.name=='cases.json'}
 report=dict(state='running',phase=phase,publication_allowed=False,method='original OCCT BRepGProp.SurfaceProperties_s(shape,props,1e-12,False)',relative_area_budget=AREA,position_budget=POSITION,native_position_budget=NATIVE_POSITION,normal_budget=NORMAL,ocp_version=OCP.__version__,ocp_binary_sha256=sha(OCP.__file__),scipy_version=scipy.__version__,numpy_version=np.__version__,python=sys.version,platform=platform.platform(),script_sha256=sha(__file__),artifact_sha256=manifest,results=[])
 save=lambda:(out/'referee.json').write_text(json.dumps(report,indent=1)+'\n')
 judged=[r for r in rows if r['kind'] in('target','part','kinked','revolved')];keys=sorted({key(r) for r in judged},key=str)
 with ProcessPoolExecutor(4) as pool:
  references=dict(zip(keys,pool.map(reference,keys)));report['references']={str(k):v for k,v in references.items()};save()
  for k,v in references.items():assert v['gauss_convergence']<1e-10 and v['derivative_check']<1e-6 and v.get('pappus_agreement',0)<1e-11 and v.get('closure',0)<1e-10 and v.get('closure_normal',0)<1e-9,(k,v)
  for part in pool.map(judge,[out]*len(judged),judged,[references[key(r)]['area'] for r in judged]):report['results']+=part
  report['occt_pipes']=list(pool.map(pipe,[(n,p,r) for n in('circle','ellipse','spline','rounded') for p in('bend','arc') for r in(False,True)]))
 assert all(sha(out/p)==h for p,h in manifest.items())
 report['sewn']=[{k:r.get(k) for k in('stem','path','accepted','counts','error')} for r in rows if r['kind']=='sewn']
 report['refusals']=[{k:r.get(k) for k in('stem','kind','accepted','error')} for r in rows if r['kind'] in('refuse','open-question')]
 count=lambda f:[sum(e['accepted'] for e in report['results'] if f(e)),sum(1 for e in report['results'] if f(e))]
 report['passed']={k:count(lambda e:e['kind']==k) for k in('target','part','kinked','revolved')}
 report['passed_targets_by_path']={p:count(lambda e:e['kind']=='target' and e['path']==p) for p in('circle','ellipse','spline','rounded','spatial')}
 for f in('native_relative_area_error','occt_relative_area_error','native_position_error','position_error','normal_error'):report['max_'+f]=max((e[f] for e in report['results'] if f in e and e['kind']!='kinked'),default=None)
 required=('part','revolved')+(('target',) if phase=='candidate' else ())
 report['state']='passed' if all(report['passed'][k][0]==report['passed'][k][1] for k in required) and not any(r['accepted'] for r in report['refusals'] if r['kind']=='refuse') else 'failed';save()
 print(json.dumps({k:v for k,v in report.items() if k in('state','phase','sewn','refusals','occt_pipes') or k.startswith(('max_','passed'))},indent=1))
 seen={}
 for e in report['results']:
  if not e['accepted']:seen.setdefault((e['kind'],e['failure']),[]).append((e['stem'],e['schema']))
 for k,v in seen.items():print(len(v),k,v[:3])
 sys.exit(report['state']!='passed')
if __name__=='__main__':main()
