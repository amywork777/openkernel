"""Fixed analytic translation-surface oracle and unchanged OCCT GProp referee.
Baseline controls only. No production candidate or custom OCCT area integration.
"""
import argparse,hashlib,json,math,platform,sys,traceback
from pathlib import Path
import OCP,scipy
from scipy.integrate import quad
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

parser=argparse.ArgumentParser();parser.add_argument('--kind',choices=['target','controls'],required=True);kind=parser.parse_args().kind
out=Path('/tmp/forge-periodic-rational-multiple-guides-candidate')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
rows=json.loads((out/'cases.json').read_text());assert len(rows)==24
sources=[out/'cases.json']+sorted(out.glob('*.step'))+sorted(out.glob('*.x_t'))
assert len(list(out.glob('*.step')))==96 and len(list(out.glob('*.x_t')))==48
manifest={p.name:sha(p) for p in sources}
report=dict(state='running',publication_allowed=False,method='original OCCT BRepGProp.SurfaceProperties_s',occt_eps=1e-12,relative_area_budget=1e-7,position_budget=1e-6,system_length_unit=1000.,ocp_version=OCP.__version__,ocp_binary_sha256=sha(OCP.__file__),scipy_version=scipy.__version__,python=sys.version,platform=platform.platform(),script_sha256=sha(__file__),artifact_sha256=manifest,results=[])
def save(): (out/('independent-'+kind+'.json')).write_text(json.dumps(report,indent=2)+'\n')
# Independent rational cubic path, not the kernel evaluator.
# Circle translations have density sqrt(zprime^2+(xprime*cos(t)+yprime*sin(t))^2).
def path(v):
 b=[(1-v)**3,3*v*(1-v)**2,3*v*v*(1-v),v**3]
 db=[-3*(1-v)**2,3*(1-v)*(1-3*v),3*v*(2-3*v),3*v*v]
 w=[1.,.8,1.2,1.];p=[(0.,0.,0.),(.4/3,-.3/6,1.),(.4/3,.3/6,2.),(0.,0.,3.)]
 den=sum(t*k for t,k in zip(b,w));dd=sum(t*k for t,k in zip(db,w))
 n=[sum(b[i]*w[i]*p[i][j] for i in range(4)) for j in range(3)]
 nd=[sum(db[i]*w[i]*p[i][j] for i in range(4)) for j in range(3)]
 return [x/den for x in n],[(d*den-x*dd)/den**2 for x,d in zip(n,nd)]
def area(tol):
 def inner(v):
  _,(x,y,z)=path(v)
  return quad(lambda t: math.sqrt(z*z+(x*math.cos(t)+y*math.sin(t))**2),0,2*math.pi,epsabs=tol,epsrel=tol)[0]
 return quad(inner,0,1,epsabs=tol,epsrel=tol)[0]
def all_entities(s,kind):
 ex=TopExp_Explorer(s,kind);values=[]
 while ex.More(): values.append(ex.Current());ex.Next()
 return values
try:
 save();a=area(1e-10);b=area(1e-12);report.update(dimensionless_analytic_area=b,analytic_relative_convergence=abs(a/b-1))
 assert abs(a/b-1)<1e-9
 for row in rows:
  assert row['accepted']
  expected=b*row['scale']**2
  native_error=abs(row['native_area' if kind=='target' else 'control_area']/expected-1)
  for schema in ['Ap214','Ap242']:
   entry=dict(key=row['key'],schema=schema,accepted=False,expected_area=expected,native_relative_area_error=native_error)
   report['results'].append(entry);save()
   step_path=out/(row['key']+('-' if kind=='target' else '-control-')+schema+'.step')
   r=STEPControl_Reader();assert r.ReadFile(str(step_path))==IFSelect_RetDone;r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0
   shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid()
   faces=all_entities(shape,TopAbs_FACE);assert len(faces)==1 and not all_entities(shape,TopAbs_SOLID)
   face=TopoDS.Face_s(faces[0]);physical_edges=sum(not BRep_Tool.IsClosed_s(TopoDS.Edge_s(e),face) for e in all_entities(face,TopAbs_EDGE));assert physical_edges==2,physical_edges
   props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-12,False);occt_area=props.Mass();relative=abs(occt_area/expected-1)
   surf=BRep_Tool.Surface_s(face);u0,u1,v0,v1=BRepTools.UVBounds_s(face);assert (u0,u1,v0,v1)==(0.,1.,0.,1.)
   worst=0.;axial=0.
   for i in range(65):
    for j in range(33):
     u=i/64;v=j/32;p=surf.Value(u,v);x,y,z=p.X(),p.Y(),p.Z()
     if row['pose']:x,y,z=y+1.3,z-.8,x-2.7
     s=row['scale'];q,_=path(v);qx,qy,qz=[c*s for c in q]
     worst=max(worst,abs(math.hypot(x-qx,y-qy)-s));axial=max(axial,abs(z-qz))
   entry.update(occt_area=occt_area,occt_relative_area_error=relative,position_error=worst,axial_error=axial,physical_edges=physical_edges,accepted=max(relative,native_error)<1e-7 and max(worst,axial)<1e-6)
   save();print(json.dumps(entry),flush=True)
 assert len(report['results'])==48 and all(e['accepted'] for e in report['results'])
 assert all(sha(out/p)==h for p,h in manifest.items())
 report.update(state='all_24_'+kind+'_both_schemas_passed',original_artifact_hashes_reverified=True);save()
except BaseException as e:
 report.update(state='blocked',error=repr(e));save();traceback.print_exc();raise
