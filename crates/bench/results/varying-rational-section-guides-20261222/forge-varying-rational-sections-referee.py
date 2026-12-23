"""Closed-form varying-denominator loft oracle and unchanged original OCCT GProp referee.
argv: artifact directory, then baseline|candidate. No custom OCCT area integration or fitting.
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

out=Path(sys.argv[1]);phase=sys.argv[2];assert phase in ('baseline','candidate')
variants=['control'] if phase=='baseline' else ['control','candidate']
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
assert OCP.__version__=='7.7.2.0' and scipy.__version__=='1.13.1'
assert sha(OCP.__file__)=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355'
rows=json.loads((out/'cases.json').read_text());assert len(rows)==24 and len({r['key'] for r in rows})==24
sources=[out/'cases.json']+sorted(out.glob('*.step'))+sorted(out.glob('*.x_t'))
assert len(list(out.glob('*.step')))==48*len(variants) and len(list(out.glob('*.x_t')))==24*len(variants)
manifest={p.name:sha(p) for p in sources}
report=dict(state='running',phase=phase,publication_allowed=False,method='original OCCT BRepGProp.SurfaceProperties_s(shape,props,1e-12,False)',occt_eps=1e-12,relative_area_budget=1e-7,position_budget=1e-6,system_length_unit=1000.,ocp_version=OCP.__version__,ocp_binary_sha256=sha(OCP.__file__),scipy_version=scipy.__version__,python=sys.version,platform=platform.platform(),script_sha256=sha(__file__),artifact_sha256=manifest,results=[])
def save(): (out/'independent-controls.json').write_text(json.dumps(report,indent=2)+'\n')
STATIONS=[0.,.5,1.];VARYING=[.55,.9,1.25];SHARED=[.9]*3
OFFSETS=[(0.,0.,0.),(.4/3,-.3/6,1.),(.4/3,.3/6,2.),(0.,0.,3.)]
def quotient(n,dn,w,dw): return [x/w for x in n],[(b*w-a*dw)/(w*w) for a,b in zip(n,dn)]
def arc(u,m):
 b=[(1-u)**2,2*u*(1-u)*m,u*u];d=[-2*(1-u),2*(1-2*u)*m,2*u]
 return quotient([b[0]+b[1],b[1]+b[2]],[d[0]+d[1],d[1]+d[2]],sum(b),sum(d))
def path(v,weights):
 b=[(1-v)**3,3*v*(1-v)**2,3*v*v*(1-v),v**3]
 d=[-3*(1-v)**2,3*(1-v)*(1-3*v),3*v*(2-3*v),3*v*v]
 return quotient([sum(b[i]*weights[i]*OFFSETS[i][j] for i in range(4)) for j in range(3)],[sum(d[i]*weights[i]*OFFSETS[i][j] for i in range(4)) for j in range(3)],sum(x*y for x,y in zip(b,weights)),sum(x*y for x,y in zip(d,weights)))
def surface(u,v,middle,weights):
 l=[2*(v-.5)*(v-1),4*v*(1-v),2*v*(v-.5)];dl=[4*v-3,4-8*v,4*v-1]
 q,dq=path(v,weights);p=list(q);su=[0.,0.,0.];sv=list(dq)
 for i in range(3):
  c,dc=arc(u,middle[i]);r=1+.2*STATIONS[i]
  for j in range(2):p[j]+=l[i]*r*c[j];su[j]+=l[i]*r*dc[j];sv[j]+=dl[i]*r*c[j]
 return p,su,sv
def area(middle,weights,tol):
 def density(u,v):
  _,a,b=surface(u,v,middle,weights)
  return math.sqrt((a[1]*b[2]-a[2]*b[1])**2+(a[2]*b[0]-a[0]*b[2])**2+(a[0]*b[1]-a[1]*b[0])**2)
 return quad(lambda v:quad(density,0,1,args=(v,),epsabs=tol,epsrel=tol,limit=200)[0],0,1,epsabs=tol,epsrel=tol,limit=200)[0]
def all_entities(s,kind):
 ex=TopExp_Explorer(s,kind);values=[]
 while ex.More(): values.append(ex.Current());ex.Next()
 return values
try:
 save();reference={}
 for variant,middle in [('control',SHARED),('candidate',VARYING)]:
  for mode in range(3):
   weights=[1.]*4 if mode==0 else [1.,.8,1.2,1.]
   a=area(middle,weights,1e-10);b=area(middle,weights,1e-12);assert abs(a/b-1)<1e-9
   reference[f'{variant}-{mode}']=dict(area=b,relative_convergence=abs(a/b-1))
 report['dimensionless_analytic_references']=reference;save()
 for row in rows:
  if phase=='baseline':assert not row['accepted'] and 'proportional aligned weights' in row['error']
  else:assert row['accepted']
  for variant in variants:
   middle=SHARED if variant=='control' else VARYING;weights=[1.]*4 if row['mode']==0 else [1.,.8,1.2,1.]
   expected=reference[f"{variant}-{row['mode']}"]['area']*row['scale']**2
   native_error=abs(row['control_area' if variant=='control' else 'native_area']/expected-1)
   for schema in ['Ap214','Ap242']:
    entry=dict(key=row['key'],variant=variant,schema=schema,accepted=False,expected_area=expected,native_relative_area_error=native_error)
    report['results'].append(entry);save()
    step_path=out/(row['key']+('-control' if variant=='control' else '')+'-'+schema+'.step')
    r=STEPControl_Reader();assert r.ReadFile(str(step_path))==IFSelect_RetDone;r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0
    shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid()
    faces=all_entities(shape,TopAbs_FACE);assert len(faces)==1 and not all_entities(shape,TopAbs_SOLID)
    face=TopoDS.Face_s(faces[0]);physical_edges=sum(not BRep_Tool.IsClosed_s(TopoDS.Edge_s(e),face) for e in all_entities(face,TopAbs_EDGE));assert physical_edges==4,physical_edges
    props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-12,False);occt_area=props.Mass();relative=abs(occt_area/expected-1)
    surf=BRep_Tool.Surface_s(face);bounds=BRepTools.UVBounds_s(face);assert max(abs(a-b) for a,b in zip(bounds,(0.,1.,0.,1.)))<1e-9,bounds
    worst=0.
    for i in range(65):
     for j in range(33):
      u=i/64;v=j/32;p=surf.Value(u,v)
      x,y,z=[c*row['scale'] for c in surface(1-u if row['reverse'] else u,v,middle,weights)[0]]
      if row['pose']:x,y,z=z+2.7,x-1.3,y+.8
      worst=max(worst,math.sqrt((p.X()-x)**2+(p.Y()-y)**2+(p.Z()-z)**2))
    entry.update(occt_area=occt_area,occt_relative_area_error=relative,position_error=worst,physical_edges=physical_edges,accepted=max(relative,native_error)<1e-7 and worst<1e-6)
    save();print(json.dumps(entry),flush=True)
 count=48*len(variants)
 assert len(report['results'])==count and all(e['accepted'] for e in report['results']),[e['key']+e['variant']+e['schema'] for e in report['results'] if not e['accepted']]
 assert all(sha(out/p)==h for p,h in manifest.items())
 report.update(state=f'all_{count}_{phase}_records_passed',original_artifact_hashes_reverified=True,max_occt_relative_area_error=max(e['occt_relative_area_error'] for e in report['results']),max_native_relative_area_error=max(e['native_relative_area_error'] for e in report['results']),max_position_error=max(e['position_error'] for e in report['results']));save()
except BaseException as e:
 report.update(state='blocked',error=repr(e));save();traceback.print_exc();raise
