"""Fixed analytic translation-surface oracle and unchanged OCCT GProp referee.
Flared periodic rational-path baseline controls only. No production candidate or custom OCCT area integration.
"""
import hashlib,json,math,platform,sys,traceback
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

out=Path('/tmp/forge-flared-periodic-rational-multiple-guides-candidate')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
rows=json.loads((out/'cases.json').read_text());assert len(rows)==24
sources=[out/'cases.json']+sorted(out.glob('*.step'))+sorted(out.glob('*.x_t'))
assert len(list(out.glob('*.step')))==96 and len(list(out.glob('*.x_t')))==48
manifest={p.name:sha(p) for p in sources}
report=dict(state='running',publication_allowed=False,method='original OCCT BRepGProp.SurfaceProperties_s',occt_eps=1e-12,relative_area_budget=1e-7,position_budget=1e-6,system_length_unit=1000.,ocp_version=OCP.__version__,ocp_binary_sha256=sha(OCP.__file__),scipy_version=scipy.__version__,python=sys.version,platform=platform.platform(),script_sha256=sha(__file__),artifact_sha256=manifest,results=[])
def save(): (out/'independent-controls.json').write_text(json.dumps(report,indent=2)+'\n')
def path_value_derivative(v):
 # Independently evaluate cubic rational translation and quotient derivative.
 b=[(1-v)**3,3*v*(1-v)**2,3*v*v*(1-v),v**3]
 d=[-3*(1-v)**2,3*(1-v)*(1-3*v),3*v*(2-3*v),3*v*v]
 weights=[1.,.8,1.2,1.]
 points=[(0.,0.,0.),(.4/3,-.3/6,1.),(.4/3,.3/6,2.),(0.,0.,3.)]
 w=sum(x*y for x,y in zip(b,weights));dw=sum(x*y for x,y in zip(d,weights))
 n=[sum(b[i]*weights[i]*points[i][j] for i in range(4)) for j in range(3)]
 dn=[sum(d[i]*weights[i]*points[i][j] for i in range(4)) for j in range(3)]
 return [x/w for x in n],[(dn[j]*w-n[j]*dw)/(w*w) for j in range(3)]
def area(flare,tol):
 def inner(v):
  _,(x,y,z)=path_value_derivative(v)
  return quad(lambda t: (1+flare*v)*math.sqrt(z*z+(flare+x*math.cos(t)+y*math.sin(t))**2),0,2*math.pi,epsabs=tol,epsrel=tol)[0]
 return quad(inner,0,1,epsabs=tol,epsrel=tol)[0]
def all_entities(s,kind):
 ex=TopExp_Explorer(s,kind);values=[]
 while ex.More(): values.append(ex.Current());ex.Next()
 return values
try:
 save();reference={}
 for flare in [.25,-.2,.4]:
  a=area(flare,1e-10);b=area(flare,1e-12)
  assert abs(a/b-1)<1e-9
  reference[flare]=dict(area=b,relative_convergence=abs(a/b-1))
 report['dimensionless_analytic_references']=reference;save()
 for row in [dict(r,variant=variant) for r in rows for variant in ['control','candidate']]:
  assert row['accepted']
  expected=reference[row['flare']]['area']*row['scale']**2
  native_error=abs(row['control_area' if row['variant']=='control' else 'native_area']/expected-1)
  for schema in ['Ap214','Ap242']:
   entry=dict(key=row['key'],variant=row['variant'],schema=schema,accepted=False,expected_area=expected,native_relative_area_error=native_error)
   report['results'].append(entry);save()
   step_path=out/(row['key']+('-control' if row['variant']=='control' else '')+'-'+schema+'.step')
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
     s=row['scale'];q,_=path_value_derivative(v)
     qx,qy,qz=[a*s for a in q]
     worst=max(worst,abs(math.hypot(x-qx,y-qy)-s*(1+row['flare']*v)));axial=max(axial,abs(z-qz))
   entry.update(occt_area=occt_area,occt_relative_area_error=relative,position_error=worst,axial_error=axial,physical_edges=physical_edges,accepted=max(relative,native_error)<1e-7 and max(worst,axial)<1e-6)
   save();print(json.dumps(entry),flush=True)
 assert len(report['results'])==96 and all(e['accepted'] for e in report['results'])
 assert all(sha(out/p)==h for p,h in manifest.items())
 report.update(state='all_24_candidates_and_controls_both_schemas_passed',original_artifact_hashes_reverified=True);save()
except BaseException as e:
 report.update(state='blocked',error=repr(e));save();traceback.print_exc();raise
