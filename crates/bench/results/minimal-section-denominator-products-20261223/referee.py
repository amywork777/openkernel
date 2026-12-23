"""Independent closed-form loft reference and unchanged original OCCT GProp referee.
argv: artifact directory, then baseline|candidate. No fitting and no custom OCCT area integration.
The reference uses only the constants below with SciPy B-splines; it never evaluates kernel output.
Position checks are dense samples, not whole-surface proofs."""
import hashlib,json,math,platform,sys,traceback
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
import OCP,scipy
from numpy.polynomial import Polynomial
from numpy.polynomial.legendre import leggauss
from scipy.integrate import quad
from scipy.interpolate import BSpline,make_interp_spline
from OCP.STEPControl import STEPControl_Reader
from OCP.IFSelect import IFSelect_RetDone
from OCP.BRepCheck import BRepCheck_Analyzer
from OCP.BRepGProp import BRepGProp
from OCP.GProp import GProp_GProps
from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID,TopAbs_EDGE
from OCP.TopExp import TopExp_Explorer
from OCP.TopoDS import TopoDS
from OCP.BRep import BRep_Tool
from OCP.BRepTools import BRepTools

AREA=1e-7;POSITION=1e-6;NATIVE_POSITION=1e-9
STATIONS=[0.,.25,.5,.75,1.];VARYING=[.6,.9,1.2,.8,.7];SHARED=[.9]*5
GROWTH=[.6,.9,1.2,.8,.7,1.,.65,1.1,.75]
OFFSETS=[(0.,0.,0.),(.4/3,-.3/6,1.),(.4/3,.3/6,2.),(0.,0.,3.)]
BREAKS=[[.4],[.4,.4],[.65],[.4,.65],[]]
BUMPS=[(.3,.1,-.2),(-.2,.25,.15),(.1,-.3,.2)]
MODES=[(False,False,[0.,1.]),(True,False,[0.,1.]),(False,False,[.2,.7]),(False,False,[0.,.45,1.]),(False,True,[0.,1.]),(True,True,[.25,.8])]
X=Polynomial([0.,1.])
def lagrange(nodes,i):
 p=Polynomial([1.])
 for j,b in enumerate(nodes):
  if j!=i:p=p*(X-b)/(nodes[i]-b)
 return p
def section(i,splines,middle):
 """Homogeneous quadratic B-spline of section i about its own origin."""
 breaks=BREAKS[i] if splines else [];k=[0.]*3+breaks+[1.]*3;r=1+.2*STATIONS[i];h=[]
 for j in range(3+len(breaks)):
  a,b=k[j+1],k[j+2];w=(1-a)*(1-b)+middle*((1-a)*b+a*(1-b))+a*b;t=math.pi*(a+b)/4
  p=(math.cos(t),math.sin(t),.05*(i-2)*math.sin(4*t)) if splines else [(1.,0.,0.),(1.,1.,0.),(0.,1.,0.)][j]
  h.append([w*r*c for c in p]+[w])
 h=np.array(h)
 if breaks==[.4,.4]:h[2]=.6*h[1]+.4*h[3] # C1 junction: a double knot without a crease
 return BSpline(np.array(k),h,2)
def quotient(h,d):
 w=h[...,3:];return h[...,:3]/w,(d[...,:3]*w-h[...,:3]*d[...,3:])/w**2
class Loft:
 """Closed form: sum L_i(v) C_i(u) + q(v) + bump(v)/W(v) * sum T_k(u) d_k, and its derivatives."""
 def __init__(self,mode,kind):
  rational,splines,rails=MODES[mode];rails=rails[:1] if kind=='one-guide' else rails
  middle=SHARED if kind=='same-weight' else VARYING
  self.curves=[section(i,splines,m) for i,m in enumerate(middle)]
  self.blend=[lagrange(STATIONS,i) for i in range(5)]
  b=[(1-X)**3,3*X*(1-X)**2,3*X**2*(1-X),X**3];w=[1.,.8,1.2,1.] if rational else [1.]*4
  self.w=sum(c*x for c,x in zip(w,b)) if rational else Polynomial([1.])
  self.n=[sum(c*o[a]*x for c,o,x in zip(w,OFFSETS,b)) for a in range(3)]
  self.bump=Polynomial([40.])
  for s in STATIONS:self.bump=self.bump*(X-s)
  self.across=[lagrange(rails,k) for k in range(len(rails))]
  self.u_breaks=[0.,.4,.65,1.] if splines else [0.,1.];self.v_breaks=[0.,1.]
 def path(self,u,v):
  t=[T(u) for T in self.across];dt=[T.deriv()(u) for T in self.across];b,db=self.bump(v),self.bump.deriv()(v)
  w,dw=self.w(v),self.w.deriv()(v);p=[];su=[];sv=[]
  for a in range(3):
   s=sum(x*d[a] for x,d in zip(t,BUMPS));ds=sum(x*d[a] for x,d in zip(dt,BUMPS))
   n=self.n[a](v)+b*s;dn=self.n[a].deriv()(v)+db*s
   p.append(n/w);su.append(b*ds/w);sv.append((dn*w-n*dw)/w**2)
  return [np.stack(np.broadcast_arrays(*x,u*0.+v*0.)[:3],-1) for x in (p,su,sv)]
 def __call__(self,u,v):
  u,v=np.asarray(u,float),np.asarray(v,float);p,su,sv=self.path(u,v)
  for c,l in zip(self.curves,self.blend):
   x,dx=quotient(c(u),c.derivative()(u));p=p+l(v)[...,None]*x;su=su+l(v)[...,None]*dx;sv=sv+l.deriv()(v)[...,None]*x
  return p,su,sv
class Growth(Loft):
 """Quadratic interpolating spline of K arcs, solved by SciPy on averaged knots, over straight rails."""
 def __init__(self,count,shared):
  at=np.arange(count)/(count-1);inner=[(a+b)/2 for a,b in zip(at[1:-2],at[2:-1])]
  self.basis=make_interp_spline(at,np.eye(count),k=2,t=np.r_[[0.]*3,inner,[1.]*3])
  self.curves=[section(0,False,.9 if shared else GROWTH[i]) for i in range(count)]
  self.u_breaks=[0.,1.];self.v_breaks=[0.,*inner,1.]
 def __call__(self,u,v):
  u,v=np.asarray(u,float),np.asarray(v,float);l,dl=self.basis(v),self.basis.derivative()(v);z=np.array([0.,0.,3.])
  p=v[...,None]*z;su=0.*p;sv=0.*p+z
  for i,c in enumerate(self.curves):
   x,dx=quotient(c(u),c.derivative()(u));p=p+l[...,i,None]*x;su=su+l[...,i,None]*dx;sv=sv+dl[...,i,None]*x
  return p,su,sv
def model(key):return Growth(*key[1:]) if key[0]=='growth' else Loft(*key[1:])
def panels(s):return [(a,b,c,d) for a,b in zip(s.u_breaks,s.u_breaks[1:]) for c,d in zip(s.v_breaks,s.v_breaks[1:])]
def density(s,u,v):
 _,a,b=s(u,v);return np.linalg.norm(np.cross(a,b),axis=-1)
def reference(key):
 s=model(key);values=[]
 for n in (32,48):
  x,w=leggauss(n);total=0.
  for a,b,c,d in panels(s):
   u=a+(b-a)*(x[:,None]+1)/2;v=c+(d-c)*(x[None,:]+1)/2
   total+=(b-a)*(d-c)/4*float(np.sum(w[:,None]*w[None,:]*density(s,u+0*v,v+0*u)))
  values.append(total)
 nested=sum(quad(lambda v:quad(lambda u:float(density(s,u,v)),a,b,epsabs=1e-10,epsrel=1e-10,limit=200)[0],c,d,epsabs=1e-10,epsrel=1e-10,limit=200)[0] for a,b,c,d in panels(s))
 h=1e-6;worst=0. # analytic derivatives against central differences
 for u in (.13,.52,.87):
  for v in (.11,.44,.91):
   _,su,sv=s(u,v);worst=max(worst,np.abs(su-(s(u+h,v)[0]-s(u-h,v)[0])/(2*h)).max(),np.abs(sv-(s(u,v+h)[0]-s(u,v-h)[0])/(2*h)).max())
 return dict(area=values[1],gauss_convergence=abs(values[0]/values[1]-1),nested_quad_agreement=abs(nested/values[1]-1),derivative_check=float(worst))
def key(row):
 return ('growth',row['count'],row['kind']=='same-weight') if row['growth'] else ('loft',row['mode'],row['kind'])
def place(p,row):
 if row['growth']:return p
 p=p*row['scale']
 if row['pose']:p=p@np.array([[2.,2.,-1.],[-1.,2.,2.],[2.,-1.,2.]])/3+np.array([2.7,-1.3,.8])
 return p
def entities(s,kind):
 ex=TopExp_Explorer(s,kind);values=[]
 while ex.More():values.append(ex.Current());ex.Next()
 return values
def examine(path,row,s,expected):
 """Raises on the first unmet requirement; returns measurements otherwise."""
 r=STEPControl_Reader();assert r.ReadFile(str(path))==IFSelect_RetDone,'STEP read failed';r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0,'no STEP root transferred'
 shape=r.OneShape();assert not shape.IsNull(),'null shape';assert BRepCheck_Analyzer(shape).IsValid(),'invalid shape'
 faces=entities(shape,TopAbs_FACE);assert len(faces)==1 and not entities(shape,TopAbs_SOLID),f'{len(faces)} faces'
 face=TopoDS.Face_s(faces[0]);edges=sum(not BRep_Tool.IsClosed_s(TopoDS.Edge_s(e),face) for e in entities(face,TopAbs_EDGE));assert edges==4,f'{edges} physical edges'
 props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-12,False);area=props.Mass()
 surf=BRep_Tool.Surface_s(face);bounds=BRepTools.UVBounds_s(face);assert max(abs(a-b) for a,b in zip(bounds,(0.,1.,0.,1.)))<1e-9,f'bounds {bounds}'
 def error(us,vs):
  got=np.array([[(lambda p:(p.X(),p.Y(),p.Z()))(surf.Value(float(u),float(v))) for v in vs] for u in us])
  u,v=np.meshgrid(1-us if row.get('reverse') else us,vs,indexing='ij')
  return float(np.linalg.norm(got-place(s(u,v)[0],row),axis=-1).max())
 grid,line=np.arange(65)/64,np.arange(257)/256
 stations=np.arange(row['count'])/(row['count']-1) if row['growth'] else np.array(STATIONS)
 rails=[0.,1.] if row['growth'] else MODES[row['mode']][2][:1 if row['kind']=='one-guide' else None]
 rails=np.array([1-u if row.get('reverse') else u for u in rails])
 return dict(occt_area=area,occt_relative_area_error=abs(area/expected-1),position_error=error(grid,np.arange(33)/32),section_error=error(line,stations),rail_error=error(rails,line))
def judge(out,row,area):
 s=model(key(row));expected=area*(1. if row['growth'] else row['scale'])**2;results=[]
 for schema in ('Ap214','Ap242'):
  e=dict(stem=row['stem'],kind=row['kind'],schema=schema,accepted=False,expected_area=expected);results.append(e)
  if not row['accepted']:e['failure']='native refusal: '+row['error'];continue
  e.update(degrees=row['degrees'],controls=row['controls'],native_relative_area_error=abs(row['native_area']/expected-1),native_position_error=row['native_position_error'])
  try:
   e.update(examine(out/f"{row['stem']}-{schema}.step",row,s,expected))
   assert row['exchange_error'] is None,'native exchange: '+str(row['exchange_error'])
   assert row['moved_rail_error'],'a moved rail was accepted'
   assert max(e['native_relative_area_error'],e['occt_relative_area_error'])<AREA,'area budget'
   assert max(e['position_error'],e['section_error'],e['rail_error'])<POSITION and e['native_position_error']<NATIVE_POSITION,'position budget'
   e['accepted']=True
  except Exception as x:e['failure']=repr(x)
 return results
def main():
 out=Path(sys.argv[1]);phase=sys.argv[2];assert phase in ('baseline','candidate')
 sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
 assert OCP.__version__=='7.7.2.0' and scipy.__version__=='1.13.1'
 assert sha(OCP.__file__)=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355'
 rows=json.loads((out/'cases.json').read_text());kinds=[r['kind'] for r in rows]
 assert {k:kinds.count(k) for k in set(kinds)}=={'target':25,'same-weight':25,'one-guide':25,'probe':8} and len({r['stem'] for r in rows})==83
 manifest={p.name:sha(p) for p in sorted(out.iterdir()) if p.suffix in ('.step','.x_t') or p.name=='cases.json'}
 report=dict(state='running',phase=phase,publication_allowed=False,method='original OCCT BRepGProp.SurfaceProperties_s(shape,props,1e-12,False)',occt_eps=1e-12,relative_area_budget=AREA,position_budget=POSITION,native_position_budget=NATIVE_POSITION,system_length_unit=1000.,ocp_version=OCP.__version__,ocp_binary_sha256=sha(OCP.__file__),scipy_version=scipy.__version__,numpy_version=np.__version__,python=sys.version,platform=platform.platform(),script_sha256=sha(__file__),artifact_sha256=manifest,results=[])
 save=lambda:(out/'referee.json').write_text(json.dumps(report,indent=1)+'\n')
 keys=sorted({key(r) for r in rows},key=str)
 with ProcessPoolExecutor(4) as pool:references=dict(zip(keys,pool.map(reference,keys)))
 report['references']={str(k):v for k,v in references.items()};save()
 for k,v in references.items():assert v['gauss_convergence']<1e-10 and v['nested_quad_agreement']<1e-9 and v['derivative_check']<1e-6,(k,v)
 with ProcessPoolExecutor(4) as pool:
  for part in pool.map(judge,[out]*len(rows),rows,[references[key(r)]['area'] for r in rows]):report['results']+=part;save()
 assert all(sha(out/p)==h for p,h in manifest.items())
 count=lambda kind:[sum(e['accepted'] for e in report['results'] if e['kind']==kind),sum(e['kind']==kind for e in report['results'])]
 report['passed']={k:count(k) for k in ('target','same-weight','one-guide','probe')}
 done=[e for e in report['results'] if e['accepted'] and e['kind']!='probe']
 for f in ('native_relative_area_error','native_position_error','occt_relative_area_error','position_error','section_error','rail_error'):report['max_'+f]=max((e[f] for e in done),default=None)
 required=('same-weight','one-guide')+(('target',) if phase=='candidate' else ())
 report['state']='passed' if all(report['passed'][k][0]==report['passed'][k][1] for k in required) else 'failed';save()
 print(json.dumps({k:v for k,v in report.items() if k in ('state','phase','passed') or k.startswith('max_')},indent=1))
 for e in report['results']:
  if not e['accepted'] or e['kind']=='probe':print(json.dumps(e))
 sys.exit(report['state']!='passed')
if __name__=='__main__':main()
