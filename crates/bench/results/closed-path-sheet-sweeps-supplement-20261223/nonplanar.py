"""Non-planar positive reference for the frozen gate. argv: fresh output directory.
The frame comes from Frenet geometry and torsion quadrature, not from the frozen referee's ODE, and
the ring is an original OCCT B-spline face. Its STEP file then goes through the frozen gate, unchanged.
The closing rule, angle taken out in proportion to the path parameter, is a definition both share.
The native fields handed to that gate are synthetic: they exercise its mechanics and say nothing
about agreement with the kernel, which still refuses these rings."""
import collections,hashlib,json,math,sys,warnings
from pathlib import Path
import numpy as np
HERE=Path(__file__).resolve().parent;FROZEN=HERE.parent/'closed-path-sheet-sweeps-20261223'
sys.dont_write_bytecode=True;sys.path.insert(0,str(FROZEN))
import referee as R
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeEdge,BRepBuilderAPI_MakeFace,BRepBuilderAPI_MakeWire,BRepBuilderAPI_Transform
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell
from OCP.Geom import Geom_BSplineCurve,Geom_BSplineSurface,Geom_BezierCurve
from OCP.STEPControl import STEPControl_AsIs,STEPControl_Writer
from OCP.TColStd import TColStd_Array1OfInteger,TColStd_Array1OfReal,TColStd_Array2OfReal
from OCP.TColgp import TColgp_Array1OfPnt,TColgp_Array2OfPnt
from OCP.gp import gp_Pnt,gp_Trsf,gp_Vec
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
P=lambda q:gp_Pnt(*map(float,q))
STRICT=dict(divide='raise',over='raise',invalid='raise')
SEEN=collections.Counter()
def frozen(call,*a):
 """Runs the frozen gate as it is, keeping every warning. Only NumPy's matmul status-flag warnings are
 known: they also arise for an array of ones times the identity, whose product is exact (matmul.log)."""
 with warnings.catch_warnings(record=True) as w,np.errstate(divide='warn',over='warn',invalid='warn'):
  warnings.simplefilter('always');result=call(*a)
 for x in w:assert str(x.message).endswith('encountered in matmul') and Path(x.filename).name=='referee.py',str(x);SEEN[str(x.message)]+=1
 return result
def same_placement(row):
 """The frozen placement against the same sums written out, which raise on any floating-point fault."""
 p=np.random.default_rng(7).uniform(-8,8,(4225,3))*row['scale'];M,o=(R.POSE,R.OFFSET) if row['pose'] else (np.eye(3),np.zeros(3))
 return float(np.abs(frozen(R.place,p/row['scale'],row)-(np.einsum('ij,jk->ik',p,M)+o)).max())
class Torsion:
 """Rotation-minimizing frame as the Frenet frame turned back by the integral of torsion."""
 def __init__(self,rev):
  self.path=R.Path3('spatial');self.rev=rev;self.third=self.path.s.derivative(3);self.x,self.w=np.polynomial.legendre.leggauss(16)
  self.knots=np.arange(81)/80;self.sums=np.r_[0.,np.cumsum([self.piece(a,np.array(b)) for a,b in zip(self.knots,self.knots[1:])])]
  t=np.linspace(0,1,4001);_,d,dd=self.travel(t);self.least_curvature=float((np.linalg.norm(np.cross(d,dd),axis=1)/np.linalg.norm(d,axis=1)**3).min())
  _,T,N,B=self.frenet(np.array(0.));z=R.unit(R.Z-T*(R.Z@T));self.start=math.atan2(z@B,z@N);self.closing=math.remainder(-self.sums[-1],2*math.pi)
 def travel(self,t):
  if not self.rev:return self.path(t)
  p,d,dd=self.path(1-t);return p,-d,dd
 def rate(self,t):
  """Torsion times speed, the turning rate of the Frenet frame about the tangent."""
  _,d,dd=self.travel(t);b=np.cross(d,dd);ddd=self.third(1-t)*-1. if self.rev else self.third(t);return np.sum(b*ddd,-1)/np.sum(b*b,-1)*np.linalg.norm(d,axis=-1)
 def piece(self,a,b):
  h=(b-a)/2;return h*np.sum(self.w*self.rate(a+h[...,None]*(self.x+1)),-1)
 def frenet(self,t):
  p,d,dd=self.travel(t);T=R.unit(d);B=R.unit(np.cross(d,dd));return p,T,np.cross(B,T),B
 def frame(self,t,panel,taken):
  """P, X, Y inside one knot interval, with the closing angle taken out by the given rule."""
  p,T,N,B=self.frenet(t);a=(self.start-self.sums[panel]-self.piece(self.knots[panel],t)-self.closing*taken(t))[...,None]
  X=np.cos(a)*N+np.sin(a)*B;return p,X,np.cross(T,X)
def section(name):
 """Control points, weights, knots and multiplicities of the fixture's own profiles."""
 if name=='arc':return [(0,0),(0,.5),(.5,.5)],[1.,R.H,1.],[0.,1.],[3,3],2
 c=[np.array(x) for x in((-.3,-.2),(-.1,.3),(.1,-.3),(.3,.2))]
 def blossom(ts):
  b=c
  for t in ts:b=[(1-t)*x+t*y for x,y in zip(b,b[1:])]
  return b[0]
 return [blossom(x) for x in((0,0,0),(0,0,.25),(0,.25,.5),(.25,.5,.75),(.5,.75,1),(.75,1,1),(1,1,1))],[1.]*7,[0.,.25,.5,.75,1.],[4,1,1,1,4],3
def ring(name,rev,taken=lambda t:t):
 """An OCCT face through the exact rails of every section control point: degree 8 on 80 intervals."""
 f=Torsion(rev);q,w,uk,um,ud=section(name);n=8;x=(1-np.cos(np.pi*(np.arange(n+1)+.5)/(n+1)))/2;basis=np.array([[math.comb(n,j)*a**j*(1-a)**(n-j) for j in range(n+1)] for a in x]);rows=[]
 ends=[];worst=0.
 for k,(a,b) in enumerate(zip(f.knots,f.knots[1:])):
  p,X,Y=f.frame(a+(b-a)*x,k,taken);rails=np.stack([p+X*u+Y*v for u,v in q]);c=np.stack([np.linalg.solve(basis,r) for r in rails])
  t=np.linspace(0,1,23);p,X,Y=f.frame(a+(b-a)*t,k,taken);e=np.array([[math.comb(n,j)*s**j*(1-s)**(n-j) for j in range(n+1)] for s in t]);worst=max(worst,max(float(np.abs(e@c[i]-(p+X*u+Y*v)).max()) for i,(u,v) in enumerate(q)))
  if rows:c[:,0]=(rows[-1][:,-1]+c[:,0])/2;rows[-1]=rows[-1][:,:-1]
  rows.append(c)
 poles=np.concatenate(rows,1);gap=float(np.abs(poles[:,0]-poles[:,-1]).max())
 if gap<1e-9:poles[:,-1]=poles[:,0]
 A=TColgp_Array2OfPnt(1,len(q),1,poles.shape[1]);W=TColStd_Array2OfReal(1,len(q),1,poles.shape[1])
 for i in range(len(q)):
  for j in range(poles.shape[1]):A.SetValue(i+1,j+1,P(poles[i,j]));W.SetValue(i+1,j+1,w[i])
 def arrays(k,m):
  a,b=TColStd_Array1OfReal(1,len(k)),TColStd_Array1OfInteger(1,len(k))
  for i,(x,y) in enumerate(zip(k,m)):a.SetValue(i+1,float(x));b.SetValue(i+1,y)
  return a,b
 (a,b),(c,d)=arrays(uk,um),arrays(f.knots,[n+1]+[n]*79+[n+1]);s=Geom_BSplineSurface(A,W,a,c,b,d,ud,n,False,False)
 smooth=all(s.RemoveVKnot(i,n-1,1e-9) for i in range(2,81)) # OCCT itself confirms one slope at every joint
 return BRepBuilderAPI_MakeFace(s,1e-7).Face(),dict(rail_fit=worst,closing_gap=gap,one_slope_at_joints=smooth,closing_angle=f.closing,least_curvature=f.least_curvature)
def corrected_frenet(name,rev):
 """OCCT's own closed pipe: a sound ring under a different closing rule."""
 c=R.Path3('spatial').controls;a=TColgp_Array1OfPnt(1,10);k=TColStd_Array1OfReal(1,11);m=TColStd_Array1OfInteger(1,11)
 for i in range(10):a.SetValue(i+1,P(c[i]))
 for i in range(11):k.SetValue(i+1,i/10);m.SetValue(i+1,1)
 s=Geom_BSplineCurve(a,k,m,3,True)
 if rev:s.Reverse()
 q,w,uk,um,ud=section(name);p,X,Y=Torsion(rev).frame(np.array(0.),0,lambda t:t);b=TColgp_Array1OfPnt(1,len(q));ww=TColStd_Array1OfReal(1,len(q));kk=TColStd_Array1OfReal(1,len(uk));mm=TColStd_Array1OfInteger(1,len(uk))
 for i,(u,v) in enumerate(q):b.SetValue(i+1,P(p+X*u+Y*v));ww.SetValue(i+1,w[i])
 for i in range(len(uk)):kk.SetValue(i+1,uk[i]);mm.SetValue(i+1,um[i])
 wire=lambda c,*r:BRepBuilderAPI_MakeWire(BRepBuilderAPI_MakeEdge(c,*r).Edge()).Wire()
 pipe=BRepOffsetAPI_MakePipeShell(wire(s,0.,1.));pipe.SetMode(False);pipe.SetTolerance(1e-8,1e-8,1e-8);pipe.Add(wire(Geom_BSplineCurve(b,ww,kk,mm,ud)));pipe.Build();assert pipe.IsDone();return pipe.Shape()
def write(shape,out,row,shift=0.):
 """Case scale and pose, then millimetres for OCCT's writer; the frozen reader works in metres."""
 t=gp_Trsf();M=R.POSE.T if row['pose'] else np.eye(3);o=R.OFFSET if row['pose'] else np.zeros(3);k=row['scale']
 t.SetValues(*(float(v) for i in range(3) for v in(*(k*M[i]),o[i]+(shift if i==0 else 0.))));m=gp_Trsf();m.SetScale(gp_Pnt(0,0,0),1000.)
 shape=BRepBuilderAPI_Transform(BRepBuilderAPI_Transform(shape,t,True).Shape(),m,True).Shape();w=STEPControl_Writer();w.Transfer(shape,STEPControl_AsIs)
 for schema in('Ap214','Ap242'):w.Write(str(out/f"{row['stem']}-{schema}.step"))
def main():
 np.seterr(**STRICT);out=Path(sys.argv[1]);out.mkdir(parents=True);pins=json.loads((FROZEN/'freeze.json').read_text())
 assert all(sha(HERE.parents[3]/p)==h for p,h in pins['files'].items() if p.endswith('.py')),'frozen gate changed'
 rows=[r for r in json.loads((FROZEN/'baseline/cases.json').read_text()) if r['kind']=='target' and r['path']=='spatial'];assert len(rows)==8
 report=dict(frozen_referee_sha256=sha(FROZEN/'referee.py'),script_sha256=sha(__file__),ocp=R.OCP.__version__,native_fields='synthetic: gate mechanics only, not kernel agreement',positives=[],negatives=[])
 report['placement_difference']=max(map(same_placement,rows));assert report['placement_difference']<1e-14
 references={k:frozen(R.reference,k) for k in {R.key(r) for r in rows}}
 for k,v in references.items():
  t=Torsion(k[4]);report.setdefault('closing_angle',[]).append(dict(profile=k[1],reverse=k[4],torsion_quadrature=t.closing,ode=v['transport_angle'],difference=t.closing-v['transport_angle'],least_curvature=t.least_curvature));assert abs(t.closing-v['transport_angle'])<1e-11
 def offer(shape,row,folder,shift=0.):
  folder.mkdir();write(shape,folder,row,shift);v=references[R.key(row)];p,_=frozen(R.expected,row);(folder/f"{row['stem']}.samples.json").write_text(json.dumps(p.reshape(-1,3).tolist()))
  return frozen(R.judge,folder,dict(row,accepted=True,problems=0,native_area=v['area']*row['scale']**2,exchange_error=None),v['area'])
 fields=('schema','accepted','failure','occt_relative_area_error','position_error','normal_error')
 made={(p,r):ring(p,r) for p in('bend','arc') for r in(False,True)}
 for row in rows:
  shape,facts=made[row['profile'],row['reverse']]
  for e in offer(shape,row,out/('positive-'+row['stem'])):report['positives'].append(dict(stem=row['stem'],**{k:e.get(k) for k in fields},**facts))
 S=R.sweep(R.key(rows[0]));grid=np.linspace(0,1,2001);speed=np.linalg.norm(S.path(grid)[1],axis=1);arc=np.r_[0.,np.cumsum((speed[1:]+speed[:-1])/2)];arc/=arc[-1]
 length=lambda rev:(lambda t:1-np.interp(1-t,grid,arc)) if rev else (lambda t:np.interp(t,grid,arc))
 for row in(r for r in rows if r['scale']==1.):
  p,r=row['profile'],row['reverse'];kinds=dict(angle_left_in=lambda:ring(p,r,lambda t:0*t)[0],angle_taken_twice=lambda:ring(p,r,lambda t:2*t)[0],spread_by_length=lambda:ring(p,r,length(r))[0],spread_smoothly=lambda:ring(p,r,lambda t:t*t*(3-2*t))[0],travelled_the_other_way=lambda:made[p,not r][0],occt_corrected_frenet=lambda:corrected_frenet(p,r))
  for name,make in list(kinds.items())+[('moved_by_1e-5',lambda:made[p,r][0])]:
   for e in offer(make(),row,out/f"negative-{name}-{row['stem']}",1e-5 if name.startswith('moved') else 0.):report['negatives'].append(dict(kind=name,stem=row['stem'],**{k:e.get(k) for k in fields}))
 good=[sum(e['accepted'] for e in report['positives']),len(report['positives'])];bad=[sum(not e['accepted'] for e in report['negatives']),len(report['negatives'])]
 report.update(known_matmul_warnings=dict(SEEN),accepted_positives=good,refused_negatives=bad,state='passed' if good[0]==good[1]==16 and bad[0]==bad[1]==56 else 'failed');(out/'nonplanar.json').write_text(json.dumps(report,indent=1)+'\n')
 print('RESULT',report['state'],good,bad)
 for x in report['closing_angle']:print('ANGLE',x)
 for x in report['positives']:print('POSITIVE',{k:v for k,v in x.items() if v is not None})
 for x in report['negatives']:
  if x['schema']=='Ap214':print('NEGATIVE',{k:v for k,v in x.items() if v is not None})
 sys.exit(report['state']!='passed')
if __name__=='__main__':main()
