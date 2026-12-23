"""Independent audit of older unequal-weight fixtures. argv: directory, baseline|candidate.
Own Cox-de Boor evaluation of the supplied curves; kernel output is only compared, never used as reference.
Original OCCT GProp call and budgets are unchanged."""
import bisect,hashlib,json,math,sys,traceback
from pathlib import Path
out=Path(sys.argv[1]);phase=sys.argv[2];assert phase in('baseline','candidate')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
rows=json.loads((out/'cases.json').read_text());assert len(rows)==7
report=dict(state='running',phase=phase,script_sha256=sha(__file__),artifact_sha256={p.name:sha(p) for p in sorted(out.iterdir()) if p.suffix in('.step','.x_t') or p.name=='cases.json'},station_budget=1e-9,results=[])
def save():(out/'legacy-audit.json').write_text(json.dumps(report,indent=2)+'\n')
def bspline(p,k,c,t):
 n=len(c);s=min(max(bisect.bisect_right(k,t)-1,p),n-1)
 while s>p and k[s]==k[s+1]:s-=1
 d=[list(c[s-p+j]) for j in range(p+1)]
 for r in range(1,p+1):
  for j in range(p,r-1,-1):
   i=s-p+j;a=(t-k[i])/(k[i+p-r+1]-k[i]);d[j]=[(1-a)*x+a*y for x,y in zip(d[j-1],d[j])]
 return d[p]
def curve(c):
 p,k=c['degree'],c['knots'];h=[[x*w for x in q]+[w] for q,w in zip(c['points'],c['weights'])]
 assert all(w>0 and math.isfinite(w) for w in c['weights']) and all(a<=b for a,b in zip(k,k[1:])) and len(k)==len(h)+p+1
 dh=[[p*(b-a)/(k[i+p+1]-k[i+1]) if k[i+p+1]>k[i+1] else 0. for a,b in zip(h[i],h[i+1])] for i in range(len(h)-1)]
 def at(t):
  n=bspline(p,k,h,t);d=bspline(p-1,k[1:-1],dh,t);w=n[3]
  return [x/w for x in n[:3]],[(d[j]*w-n[j]*d[3])/(w*w) for j in range(3)]
 return at
dist=lambda a,b:math.sqrt(sum((x-y)**2 for x,y in zip(a,b)))
def lagrange(vs,v):
 l=[];d=[]
 for j,a in enumerate(vs):
  o=[b for i,b in enumerate(vs) if i!=j];q=math.prod(a-b for b in o)
  l.append(math.prod(v-b for b in o)/q);d.append(sum(math.prod(v-b for b in o if b!=e) for e in o)/q)
 return l,d
def model(row):
 # Lagrange blend of supplied Cartesian sections plus the guide residual, constant or linear across u.
 vs=row['stations'];cs=[curve(c) for c in row['sections']];gs=sorted([(g['parameter'],curve(g['curve'])) for g in row['guides']],key=lambda g:g[0])
 assert row['degree']>=len(vs)-1
 held=[[c(u)[0] for c in cs] for u,_ in gs]
 def at(u,v):
  l,dl=lagrange(vs,v);e=[c(u) for c in cs]
  p=[sum(a*x[0][k] for a,x in zip(l,e)) for k in range(3)];su=[sum(a*x[1][k] for a,x in zip(l,e)) for k in range(3)];sv=[sum(a*x[0][k] for a,x in zip(dl,e)) for k in range(3)]
  r=[]
  for (_,g),h in zip(gs,held):
   q,dq=g(v);r.append(([q[k]-sum(a*x[k] for a,x in zip(l,h)) for k in range(3)],[dq[k]-sum(a*x[k] for a,x in zip(dl,h)) for k in range(3)]))
  if len(r)==1:b=[1.];db=[0.]
  else:
   a0,a1=gs[0][0],gs[1][0];assert len(r)==2;b=[(a1-u)/(a1-a0),(u-a0)/(a1-a0)];db=[-1/(a1-a0),1/(a1-a0)]
  for k in range(3):
   p[k]+=sum(x*y[0][k] for x,y in zip(b,r));su[k]+=sum(x*y[0][k] for x,y in zip(db,r));sv[k]+=sum(x*y[1][k] for x,y in zip(b,r))
  return p,su,sv
 return at,cs,gs
def normal(a,b):return math.sqrt((a[1]*b[2]-a[2]*b[1])**2+(a[2]*b[0]-a[0]*b[2])**2+(a[0]*b[1]-a[1]*b[0])**2)
try:
 save()
 for row in rows:
  at,cs,gs=model(row);vs=row['stations'];e=dict(name=row['name'],native_accepted=row['accepted'],native_error=row.get('error'));report['results'].append(e)
  e['station_distances']=[[dist(c(u)[0],g(v)[0]) for c,v in zip(cs,vs)] for u,g in gs]
  e['section_shape_change']=max(dist([x-y for x,y in zip(cs[0](i/64)[0],cs[0](0.)[0])],[x-y for x,y in zip(cs[1](i/64)[0],cs[1](0.)[0])]) for i in range(65))
  met=max(map(max,e['station_distances']))<=1e-9;e['stations_met']=met;assert met==row['stations_met']
  if not met:
   assert not row['accepted'];e['verdict']='true negative: a rail misses its section station';save();continue
  e['complete_section_residual']=max(dist(at(i/256,v)[0],c(i/256)[0]) for c,v in zip(cs,vs) for i in range(257))
  e['complete_guide_residual']=max(dist(at(u,j/256)[0],g(j/256)[0]) for u,g in gs for j in range(257))
  e['minimum_normal']=min(normal(*at((i+.5)/64,j/32)[1:]) for i in range(64) for j in range(33))
  assert max(e['complete_section_residual'],e['complete_guide_residual'])<1e-9 and e['minimum_normal']>1e-6
  e['verdict']='geometrically consistent: every station, complete section and complete guide is met'
  if phase=='baseline':
   assert not row['accepted'] and 'proportional aligned weights' in row['error'];save();continue
  assert row['accepted'],row.get('error')
  import OCP
  from numpy.polynomial.legendre import leggauss
  from OCP.STEPControl import STEPControl_Reader
  from OCP.IFSelect import IFSelect_RetDone
  from OCP.BRepCheck import BRepCheck_Analyzer
  from OCP.BRepGProp import BRepGProp
  from OCP.GProp import GProp_GProps
  from OCP.TopAbs import TopAbs_FACE,TopAbs_SOLID
  from OCP.TopExp import TopExp_Explorer
  from OCP.TopoDS import TopoDS
  from OCP.BRep import BRep_Tool
  assert OCP.__version__=='7.7.2.0' and sha(OCP.__file__)=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355'
  ku=sorted(set(row['sections'][0]['knots']))
  def area(n):
   x,w=leggauss(n);total=0.
   for a,b in zip(ku,ku[1:]):
    for x0,w0 in zip(x,w):
     for x1,w1 in zip(x,w):total+=w0*w1*(b-a)/4*normal(*at(a+(b-a)*(x0+1)/2,(x1+1)/2)[1:])
   return total
  coarse,want=area(20),area(28);e['reference_area']=want;e['reference_convergence']=abs(coarse/want-1);assert e['reference_convergence']<1e-9
  e['native_relative_area_error']=abs(row['native_area']/want-1);e['occt']=[]
  for schema in('Ap214','Ap242'):
   r=STEPControl_Reader();assert r.ReadFile(str(out/f"{row['name']}-{schema}.step"))==IFSelect_RetDone;r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0
   shape=r.OneShape();assert BRepCheck_Analyzer(shape).IsValid();x=TopExp_Explorer(shape,TopAbs_FACE);face=TopoDS.Face_s(x.Current());x.Next();assert not x.More() and not TopExp_Explorer(shape,TopAbs_SOLID).More()
   props=GProp_GProps();BRepGProp.SurfaceProperties_s(shape,props,1e-12,False);s=BRep_Tool.Surface_s(face)
   value=lambda u,v:(lambda p:(p.X(),p.Y(),p.Z()))(s.Value(u,v))
   o=dict(schema=schema,area=props.Mass(),relative_area_error=abs(props.Mass()/want-1),position_error=max(dist(value(i/64,j/32),at(i/64,j/32)[0]) for i in range(65) for j in range(33)),
    section_error=max(dist(value(i/256,v),c(i/256)[0]) for c,v in zip(cs,vs) for i in range(257)),guide_error=max(dist(value(u,j/256),g(j/256)[0]) for u,g in gs for j in range(257)))
   o['accepted']=max(o['relative_area_error'],e['native_relative_area_error'])<1e-7 and max(o['position_error'],o['section_error'],o['guide_error'])<1e-6;e['occt'].append(o);save();assert o['accepted'],o
 report['state']='passed';save()
 for e in report['results']:print(json.dumps(e))
except BaseException as x:
 report.update(state='blocked',error=repr(x));save();traceback.print_exc();raise
