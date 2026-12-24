"""Stronger gate for rings round a rounded rectangle, beside the frozen gate and never instead of it.
argv: output directory of closed_path_sheet_supplement, fresh scratch directory, then prerequisite|candidate.
One judge serves original OCCT's reading of a STEP file and the kernel's own bodies. For every face it
holds positions, oriented normals and one smooth piece of the path; for every edge its use, direction and
place; then two closed rims, the coverage of the ring and its area. The expected geometry is exact: the
height and signed distance of a point from the rounded rectangle are its profile coordinates.
Samples are dense, not whole-surface proofs."""
import collections,copy,hashlib,json,math,sys
from concurrent.futures import ProcessPoolExecutor
from functools import lru_cache
from pathlib import Path
import numpy as np
import nonplanar as N
from nonplanar import R,FROZEN,HERE,STRICT,sha,section,P
from OCP.BRep import BRep_Builder,BRep_Tool
from OCP.BRepAdaptor import BRepAdaptor_Curve
from OCP.BRepBuilderAPI import BRepBuilderAPI_Copy,BRepBuilderAPI_MakeEdge,BRepBuilderAPI_MakeFace,BRepBuilderAPI_Sewing,BRepBuilderAPI_MakeWire,BRepBuilderAPI_Transform
from OCP.BRepOffsetAPI import BRepOffsetAPI_MakePipeShell
from OCP.GC import GC_MakeArcOfCircle
from OCP.Geom import Geom_BSplineCurve,Geom_BSplineSurface
from OCP.TColStd import TColStd_Array1OfInteger,TColStd_Array1OfReal,TColStd_Array2OfReal
from OCP.TColgp import TColgp_Array1OfPnt,TColgp_Array2OfPnt
from OCP.TopAbs import TopAbs_VERTEX
from OCP.TopoDS import TopoDS,TopoDS_Shell
from OCP.gp import gp_Dir,gp_Pnt,gp_Trsf,gp_Vec
VERSION=1;AREA=1e-7;POSITION=1e-6;NATIVE_POSITION=1e-9;NORMAL=1e-5
G=np.r_[0.,(np.arange(31)+.382)/31,1.] # ends, and points between that no halved span or interpolation site shares
HALF=np.array([4.5,2.5]);RADIUS=1.5
# Smooth pieces of the path, anticlockwise from the middle of the right side: lines 0 2 4 6, arcs 1 3 5 7.
LINES={0:(0,1),2:(1,1),4:(0,-1),6:(1,-1)};ARCS={1:(1,1),3:(-1,1),5:(-1,-1),7:(1,-1)}
JOINTS=np.array([[6,2.5],[4.5,4],[-4.5,4],[-6,2.5],[-6,-2.5],[-4.5,-4],[4.5,-4],[6,-2.5]]);START=np.array([6.,0.])
def fail(ok,text):
 if not ok:raise AssertionError(text)
def local(p,row,point=True):
 p=np.asarray(p,float)
 if point:p=p-(R.OFFSET if row['pose'] else 0.)
 if row['pose']:p=np.einsum('ij,kj->ik',p,R.POSE)
 return p/row['scale'] if point else p
def measure(p,row):
 """Exact profile coordinates, nearest profile point, foot on the path and expected oriented normal."""
 q=local(p,row);side=-1. if row['reverse'] else 1.;s=np.where(q[:,:2]<0,-1.,1.);d=np.abs(q[:,:2])-HALF;corner=(d>0).all(1);far=np.hypot(*np.maximum(d,0).T)
 e=np.zeros((len(q),2));e[corner]=d[corner]/far[corner][:,None];axis=d.argmax(1);flat=~corner;e[flat,axis[flat]]=1.;e*=s
 distance=np.where(corner,far,d.max(1))-RADIUS;foot=q[:,:2]-distance[:,None]*e;c=np.c_[q[:,2],side*distance]
 grid=np.linspace(0,1,2001);curve=R.profile(row['profile'],grid)[0];u=np.concatenate([grid[((a[:,None]-curve[None])**2).sum(-1).argmin(1)] for a in np.array_split(c,max(1,len(c)//500))])
 for _ in range(8):x,dx=R.profile(row['profile'],u);u=np.clip(u-((x-c)*dx).sum(-1)/(dx*dx).sum(-1),0,1)
 x,dx=R.profile(row['profile'],u);o=np.c_[e,np.zeros(len(q))];T=side*np.cross(R.Z,o);normal=R.unit(np.cross(dx[:,:1]*R.Z+side*dx[:,1:]*o,T))
 return dict(q=q,u=u,off=np.hypot(*(x-c).T),foot=foot,normal=normal)
def pieces(foot,tol):
 d=np.abs(foot)-HALF;s=np.sign(foot);out=[k for k,(a,g) in LINES.items() if (s[:,a]==g).all() and (d[:,1-a]<=tol).all()]
 return out+[k for k,(a,b) in ARCS.items() if (d>=-tol).all() and (s==(a,b)).all()]
def along(foot):
 """Length travelled anticlockwise from the start, in [0,total)."""
 d=np.abs(foot)-HALF;a=np.arctan2(foot[:,1]-np.clip(foot[:,1],-2.5,2.5),foot[:,0]-np.clip(foot[:,0],-4.5,4.5));out=np.zeros(len(foot));arc=RADIUS*math.pi/2;base=dict(zip(range(8),np.cumsum([0,2.5,arc,9,arc,5,arc,9])))
 for i,(x,y) in enumerate(foot):
  if (d[i]>0).all():k=next(k for k,v in ARCS.items() if v==(np.sign(x),np.sign(y)));out[i]=base[k]+RADIUS*((a[i]-(k-1)/2*math.pi/2)%(2*math.pi))
  elif d[i,0]>d[i,1]:out[i]=(y if x>0 else base[4]+2.5-y)
  else:out[i]=(base[2]+4.5-x if y>0 else base[6]+4.5+x)
 return out%TOTAL
TOTAL=2*(9+5)+2*math.pi*RADIUS
def judge(model,row,position):
 """Raises on the first unmet requirement; returns the measurements."""
 k=row['scale'];tol=position/k;out=collections.OrderedDict(faces=len(model['faces']));worst=0.;turn=0.;where=[];cover=collections.defaultdict(list)
 for i,f in enumerate(model['faces']):
  m=measure(f['points'],row);worst=max(worst,float(m['off'].max())*k);fail(np.isfinite(m['q']).all() and worst<position,f'position budget, face {i}: {worst:.2e}')
  got=pieces(m['foot'],tol);fail(got,f'face {i} crosses a curvature jump');where.append(got[0])
  turn=max(turn,float(np.linalg.norm(local(f['normals'],row,False)-m['normal'],axis=1).max()));fail(turn<NORMAL,f'normal budget, face {i}: {turn:.2e}')
  fail(m['u'].min()<1e-6 and m['u'].max()>1-1e-6,f'face {i} does not reach both ends of the profile')
  s=along(m['foot'])
  if got[0]==0:s=(s+TOTAL/2)%TOTAL-TOTAL/2 # the side through the start
  cover[got[0]].append((float(s.min()),float(s.max()),i))
 out.update(position_error=worst,normal_error=turn);fail(set(cover)==set(range(8)),f'pieces present: {sorted(cover)}')
 arc=RADIUS*math.pi/2;base=np.cumsum([-2.5,5,arc,9,arc,5,arc,9,arc])
 for p,spans in cover.items():
  spans.sort();at=[base[p]]+[x for a,b,_ in spans for x in(a,b)]+[base[p+1]];fail(all(abs(a-b)<max(10*tol,1e-7) for a,b in zip(at[::2],at[1::2])),f'piece {p} not covered once: {spans}')
 rims=[];joints=set();edge=0.
 for n,e in enumerate(model['edges']):
  m=measure(e['points'],row);edge=max(edge,float(m['off'].max())*k);fail(edge<position,f'edge {n} off the ring: {edge:.2e}');uses=e['uses'];fail(len(uses) in(1,2),f'edge {n} bounds {len(uses)} faces')
  if len(uses)==2:
   fail(uses[0][0]!=uses[1][0],f'edge {n} is a false seam of one face');fail(uses[0][1]!=uses[1][1],f'edge {n} is used twice in one direction')
   j=[i for i,x in enumerate([*JOINTS,START]) if (np.hypot(*(m['foot']-x).T)<=2*tol).all()];fail(j,f'edge {n} joins faces away from a line-to-arc joint');fail(j[0] not in joints,'joint repeated');joints.add(j[0])
   fail(m['u'].min()<1e-6 and m['u'].max()>1-1e-6,f'edge {n} does not cross the ring')
  else:rims.append((e,uses[0][1],m))
 fail(joints>=set(range(8)),f'joints present: {sorted(joints)}');loops=[]
 while rims:
  chain=[rims.pop()];first,at=(lambda e,w,_:(e['ends'] if w else e['ends'][::-1]))(*chain[0])
  while at!=first:
   i=next((i for i,(e,w,_) in enumerate(rims) if (e['ends'] if w else e['ends'][::-1])[0]==at),None);fail(i is not None,'open rim');chain.append(rims.pop(i));e,w,_=chain[-1];at=(e['ends'] if w else e['ends'][::-1])[1]
  loops.append(chain)
 fail(len(loops)==2,f'{len(loops)} rims');seen=set();side=-1. if row['reverse'] else 1.
 for chain in loops:
  end=0 if chain[0][2]['u'][0]<.5 else 1;target=R.profile(row['profile'],np.array([float(end)]))[0][0];total=0.
  for e,w,m in chain:
   q=m['q'];d=np.abs(q[:,:2])-HALF;y=side*(np.hypot(*np.maximum(d,0).T)+np.minimum(d.max(1),0)-RADIUS);edge=max(edge,float(np.hypot(q[:,2]-target[0],y-target[1]).max())*k);fail(edge<position,f'rim away from the profile end: {edge:.2e}')
   a=np.unwrap(np.arctan2(q[:,1],q[:,0]));step=np.diff(a if w else a[::-1]);fail((step>0).all() or (step<0).all(),'rim turns back');total+=step.sum()
  # The boundary keeps the face on its left: forwards at the profile's end, backwards at its start.
  want=2*math.pi*side*(1 if end else -1);fail(abs(total-want)<1e-6,f'rim {end} turns {total:.4f}, not {want:.4f}');seen.add(end)
 fail(seen=={0,1},'both rims on one end of the profile');out['edge_error']=edge
 want=reference(row['profile'],row['reverse']);total=sum(want)*k*k;out['relative_area_error']=abs(model['area']/total-1);fail(out['relative_area_error']<AREA,f"area budget: {out['relative_area_error']:.2e}")
 if 'areas' in model:
  got=collections.Counter()
  for a,p in zip(model['areas'],where):got[p]+=a
  out['piece_area_error']=max(abs(got[p]/(want[p]*k*k)-1) for p in range(8));fail(out['piece_area_error']<AREA,f"piece area budget: {out['piece_area_error']:.2e}")
 fail(model['valid'],'body check');return out
@lru_cache(None)
def reference(profile,reverse):
 """Areas of the eight smooth pieces, from the frozen referee's own integrand."""
 b=R.Path3('rounded').breaks;row=dict(path='rounded',profile=profile,twist=[0.],law=[1.],reverse=reverse);cut=lambda i:(1-b[i+1],1-b[i]) if reverse else (b[i],b[i+1]);a=[R.Sweep(row,*cut(i)).area(40) for i in range(9)]
 return [a[0]+a[8]]+a[1:8]
def native(path):
 """A kernel body as it wrote itself down. Vertices are matched by equal coordinates."""
 b=json.loads(Path(path).read_text());grab=lambda x:np.array(x,float)
 for e in b['edges']:
  fail(e['ends'] is None or (np.hypot.reduce(grab(e['ends'])-grab(e['points'])[[0,-1]],axis=1)<1e-8).all(),'edge points against its ends')
 return dict(valid=b['problems']==0,area=b['area'],faces=[dict(points=grab(f['points']),normals=grab(f['normals'])) for f in b['faces']],edges=[dict(points=grab(e['points']),ends=[tuple(x) for x in e['ends']] if e['ends'] else ['ring','ring'],uses=[tuple(x) for x in e['uses']]) for e in b['edges']])
def occt(shape):
 """The same facts as original OCCT holds them, orientation included."""
 faces=[TopoDS.Face_s(f) for f in R.entities(shape,R.TopAbs_FACE)];fail(not R.entities(shape,R.TopAbs_SOLID),'solid');edges=[];vertices=[];out=[];areas=[]
 def number(v):
  i=next((i for i,x in enumerate(vertices) if x.IsSame(v)),None)
  if i is None:vertices.append(v);i=len(vertices)-1
  return i
 def mass(s):q=R.GProp_GProps();R.BRepGProp.SurfaceProperties_s(s,q,1e-12,False);return q.Mass()
 for n,f in enumerate(faces):
  s=BRep_Tool.Surface_s(f);b=R.BRepTools.UVBounds_s(f);flip=-1. if f.Orientation()==R.TopAbs_REVERSED else 1.;p,du,dv=gp_Pnt(),gp_Vec(),gp_Vec();a,c=[],[]
  for x in G:
   for y in G:s.D1(float(b[0]+(b[1]-b[0])*x),float(b[2]+(b[3]-b[2])*y),p,du,dv);m=du.Crossed(dv);a.append((p.X(),p.Y(),p.Z()));c.append((m.X(),m.Y(),m.Z()))
  out.append(dict(points=np.array(a),normals=flip*R.unit(np.array(c))));areas.append(mass(f))
  for e in R.entities(f,R.TopAbs_EDGE):
   e=TopoDS.Edge_s(e);w=e.Orientation()!=R.TopAbs_REVERSED;i=next((i for i,x in enumerate(edges) if x[0].IsSame(e)),None)
   if i is None:edges.append((e,[]));i=len(edges)-1
   edges[i][1].append((n,w))
 lines=[]
 for e,uses in edges:
  c=BRepAdaptor_Curve(e);t=c.FirstParameter()+(c.LastParameter()-c.FirstParameter())*np.r_[0.,(np.arange(63)+.382)/63,1.];q=[c.Value(float(x)) for x in t]
  # The adaptor follows the curve; first and last vertices are those of the forward edge.
  lines.append(dict(points=np.array([(x.X(),x.Y(),x.Z()) for x in q]),ends=[number(R.TopExp.FirstVertex_s(e)),number(R.TopExp.LastVertex_s(e))],uses=uses))
 return dict(valid=R.BRepCheck_Analyzer(shape).IsValid(),area=mass(shape),areas=areas,faces=out,edges=lines)
def read(path):
 r=R.STEPControl_Reader();fail(r.ReadFile(str(path))==R.IFSelect_RetDone,'STEP read failed');r.SetSystemLengthUnit(1000.);fail(r.TransferRoots()>0,'no STEP root transferred');return r.OneShape()
def pipe(profile,reverse,cut=None):
 """Original OCCT's own pipe round lines and arcs, on the reference side."""
 wire=BRepBuilderAPI_MakeWire();side=-1. if reverse else 1.
 for p,w,_ in R.Path3('rounded').pieces:
  if w[1]==1:wire.Add(BRepBuilderAPI_MakeEdge(P(p[0]),P(p[2])).Edge())
  else:c=p[0]+p[2]-p[1];wire.Add(BRepBuilderAPI_MakeEdge(GC_MakeArcOfCircle(P(p[0]),P(c+R.unit(p[1]-c)*RADIUS),P(p[2])).Value()).Edge())
 q,w,k,m,d=section(profile);a=TColgp_Array1OfPnt(1,len(q));b=TColStd_Array1OfReal(1,len(q));c=TColStd_Array1OfReal(1,len(k));e=TColStd_Array1OfInteger(1,len(k))
 for i,(x,y) in enumerate(q):a.SetValue(i+1,P((6+side*y,0,x)));b.SetValue(i+1,w[i])
 for i in range(len(k)):c.SetValue(i+1,k[i]);e.SetValue(i+1,m[i])
 curve=Geom_BSplineCurve(a,b,c,e,d);edge=BRepBuilderAPI_MakeEdge(curve,0.,cut or 1.).Edge()
 s=BRepOffsetAPI_MakePipeShell(wire.Wire());s.SetMode(gp_Dir(0,0,1));s.SetTolerance(1e-8,1e-8,1e-8);s.Add(BRepBuilderAPI_MakeWire(edge).Wire());s.Build();assert s.IsDone();s=s.Shape()
 return sided(s,profile,reverse)
def exact(profile,reverse):
 """Another ring, made apart from the pipe: each line and arc is one exact rational B-spline face, joined by
 original OCCT's sewing. The pipe's faces of extrusion and revolution are not converted or reused."""
 q,w,k,m,d=section(profile);side=-1. if reverse else 1.;sew=BRepBuilderAPI_Sewing(1e-9);todo=R.Path3('rounded').pieces
 if reverse:todo=[((p[2],p[1],p[0]),v,n) for p,v,n in todo[::-1]]
 def arrays(x,y):
  a,b=TColStd_Array1OfReal(1,len(x)),TColStd_Array1OfInteger(1,len(x))
  for i,(u,v) in enumerate(zip(x,y)):a.SetValue(i+1,float(u));b.SetValue(i+1,v)
  return a,b
 (a,b),(e,f)=arrays(k,m),arrays([0.,1.],[3,3])
 for p,v,_ in todo:
  # A level curve at signed distance y is again a line or an arc: its middle control point is where its ends' tangents meet.
  A=TColgp_Array2OfPnt(1,len(q),1,3);W=TColStd_Array2OfReal(1,len(q),1,3);n=[side*R.unit(np.cross(t,R.Z)) for t in(p[1]-p[0],p[2]-p[1])]
  for i,(x,y) in enumerate(q):
   low,high=p[0]+side*y*n[0],p[2]+side*y*n[1];middle=(low+high)/2 if v[1]==1 else p[1]+side*y*(n[0]+n[1])
   for j,z in enumerate((low,middle,high)):A.SetValue(i+1,j+1,P(z+x*R.Z));W.SetValue(i+1,j+1,w[i]*v[j])
  sew.Add(BRepBuilderAPI_MakeFace(Geom_BSplineSurface(A,W,a,e,b,f,d,2,False,False),1e-9).Face())
 sew.Perform();return sided(sew.SewedShape(),profile,reverse)
def sided(s,profile,reverse):
 m=occt(s);row=dict(profile=profile,reverse=reverse,scale=1.,pose=False);agree=np.einsum('ij,ij->i',m['faces'][0]['normals'],measure(m['faces'][0]['points'],row)['normal'])
 assert (agree>.5).all() or (agree<-.5).all();return s if agree[0]>0 else s.Reversed()
def shell(faces):
 s=TopoDS_Shell();b=BRep_Builder();b.MakeShell(s);[b.Add(s,f) for f in faces];return s
def moved(s,x):t=gp_Trsf();t.SetTranslation(gp_Vec(x,0,0));return BRepBuilderAPI_Transform(s,t,True).Shape()
def attempt(make,row,position):
 try:return dict(accepted=True,**judge(make(),row,position))
 except AssertionError as x:return dict(accepted=False,failure=str(x))
def strict():np.seterr(**STRICT)
def one(job):
 """Every record that belongs to one line of cases.json."""
 row,source,scratch=job;results=[];add=lambda group,kind,row,seen,want,r,reason='':results.append(dict(group=group,kind=kind,stem=row['stem'],seen_by=seen,expected='accept' if want else 'refuse',as_expected=r['accepted']==want and any(x in r.get('failure','') for x in(reason if isinstance(reason,tuple) else (reason,))),**r))
 # What the kernel really makes.
 if not row['accepted']:results.append(dict(group='kernel',kind=row['kind'],stem=row['stem'],seen_by='kernel',expected='accept',as_expected=False,accepted=False,failure='native refusal: '+row['error']))
 if row['accepted']:
  good=row['kind']!='halves';why='' if good else 'crosses a curvature jump';assert row['export_error'] is None,row
  for x in('native','Ap214','Ap242','xt'):add('kernel',row['kind'],row,'kernel, '+x,good,attempt(lambda:native(source/f"{row['stem']}-{x}.json"),row,NATIVE_POSITION),why)
  for x in('Ap214','Ap242'):add('kernel',row['kind'],row,'original OCCT, '+x,good,attempt(lambda:occt(read(source/f"{row['stem']}-{x}.step")),row,POSITION),why)
 if row['kind']=='target': # rings original OCCT makes
  p,r=row['profile'],row['reverse'];made=exact(p,r)
  for group,shape in(('OCCT ring',made),('OCCT pipe',pipe(p,r))):
   folder=scratch/group.replace(' ','-')/row['stem'];folder.mkdir(parents=True);N.write(shape,folder,row)
   for x in('Ap214','Ap242'):add(group,row['profile'],row,'original OCCT, '+x,True,attempt(lambda:occt(read(folder/f"{row['stem']}-{x}.step")),row,POSITION))
  if row['scale']!=1.:return results
  faces=[TopoDS.Face_s(f) for f in R.entities(made,R.TopAbs_FACE)];plain=dict(row,pose=False);copied=lambda s:BRepBuilderAPI_Copy(s).Shape()
  wrong=dict(one_face_reversed=(lambda:shell(faces[:3]+[faces[3].Reversed()]+faces[4:]),'normal'),every_face_reversed=(lambda:made.Reversed(),'normal'),face_missing=(lambda:shell(faces[:3]+faces[4:]),'pieces present'),
   face_twice=(lambda:shell(faces+[faces[3]]),'not covered once'),face_copied_on_top=(lambda:shell(faces+[TopoDS.Face_s(copied(faces[3]))]),'not covered once'),faces_not_joined=(lambda:shell([TopoDS.Face_s(copied(f)) for f in faces]),'joints present'),
   ring_moved_1e_5=(lambda:moved(made,1e-5),'position'),one_face_moved_1e_5=(lambda:shell(faces[:3]+[TopoDS.Face_s(moved(faces[3],1e-5))]+faces[4:]),'position'),other_profile=(lambda:exact('arc' if p=='bend' else 'bend',r),'position'),
   travelled_the_other_way=(lambda:exact(p,not r),''),profile_cut_short_1e_4=(lambda:pipe(p,r,1-1e-4),'both ends'))
  for name,(make,why) in wrong.items():add('OCCT ring',name,plain,'original OCCT, in memory',False,attempt(lambda:occt(make()),plain,POSITION),why)
 if row['kind']=='pieces' and row['accepted']: # one fault put into the record of a real kernel body
  base=native(source/f"{row['stem']}-native.json")
  def flip(b):b['faces'][3]['normals']*=-1
  def flip_all(b):
   for f in b['faces']:f['normals']*=-1
  def drop(b):b['faces'].pop();b['edges']=[dict(e,uses=[u for u in e['uses'] if u[0]!=8]) for e in b['edges'] if any(u[0]!=8 for u in e['uses'])]
  def shift(b):b['faces'][2]['points'][:,0]+=3e-9;b['faces'][2]['points'][:,1]+=3e-9;b['faces'][2]['points'][:,2]+=3e-9
  def twist(b):e=next(e for e in b['edges'] if len(e['uses'])==2);e['uses'][0]=(e['uses'][0][0],not e['uses'][0][1])
  def split(b):e=next(e for e in b['edges'] if len(e['uses'])==2);b['edges'].append(dict(e,uses=e['uses'][:1]));e['uses']=e['uses'][1:]
  def rim(b):e=next(e for e in b['edges'] if len(e['uses'])==1);e['points']=e['points']+3e-9
  for f,why in((flip,'normal'),(flip_all,'normal'),(drop,'not covered once'),(shift,'position'),(twist,'one direction'),(split,('joints present','rims')),(rim,'off the ring')):
   b=copy.deepcopy(base);f(b);add('altered kernel record',f.__name__,row,'kernel, altered',False,attempt(lambda:b,row,NATIVE_POSITION),why)
 return results
def label(x):return (x['group'],x['kind'] if x['group'] in('kernel','OCCT pipe') else x['expected'])
def main():
 np.seterr(**STRICT);source=Path(sys.argv[1]);scratch=Path(sys.argv[2]);phase=sys.argv[3];assert phase in('prerequisite','candidate');scratch.mkdir(parents=True)
 pins=json.loads((FROZEN/'freeze.json').read_text());assert all(sha(HERE.parents[3]/p)==h for p,h in pins['files'].items() if p.endswith('.py')),'frozen gate changed'
 rows=json.loads((source/'cases.json').read_text());kinds=collections.Counter(r['kind'] for r in rows);assert kinds=={'target':8,'pieces':8,'halves':4,'solid':6},kinds
 with ProcessPoolExecutor(4,initializer=strict) as pool:results=[x for part in pool.map(one,[(r,source,scratch) for r in rows if r['kind']!='solid']) for x in part]
 solids=[solid(r,source) for r in rows if r['kind']=='solid']
 count=lambda f:[sum(x['as_expected'] for x in results if f(x)),sum(1 for x in results if f(x))];groups=collections.OrderedDict((g,count(lambda x:label(x)==g)) for g in dict.fromkeys(label(x) for x in results))
 need=[x for x in results if (phase=='candidate' or x['kind']!='target') and (x['group'],x['kind'])!=('OCCT pipe','bend')];state='passed' if all(x['as_expected'] for x in need) else 'failed'
 best=lambda f,k:max((x[k] for x in results if f(x) and x['accepted'] and k in x),default=None)
 report=dict(version=VERSION,state=state,phase=phase,frozen_referee_sha256=sha(FROZEN/'referee.py'),script_sha256=sha(__file__),ocp=R.OCP.__version__,budgets=dict(area=AREA,position=POSITION,native_position=NATIVE_POSITION,normal=NORMAL),as_expected={' / '.join(g):v for g,v in groups.items()},largest={w:{k:best(f,k) for k in('position_error','edge_error','normal_error','relative_area_error','piece_area_error')} for w,f in(('kernel pieces, kernel readers',lambda x:x['kind']=='pieces' and x['seen_by'].startswith('kernel')),('kernel pieces, original OCCT',lambda x:x['kind']=='pieces' and 'OCCT' in x['seen_by']),('OCCT rings',lambda x:x['group']=='OCCT ring'),('OCCT pipes',lambda x:x['group']=='OCCT pipe'))},solid_precedent_information_only=solids,inputs={p.name:sha(p) for p in sorted(source.iterdir())},results=results)
 (scratch/'rounded.json').write_text(json.dumps(report,indent=1)+'\n');print('RESULT',json.dumps({k:v for k,v in report.items() if k not in('results','inputs')},indent=1))
 for x in results:
  if not x['as_expected'] or x['expected']=='refuse':print('OK ' if x['as_expected'] else 'BAD',x['group'],'|',x['kind'],'|',x['stem'],'|',x['seen_by'],'|',x.get('failure','accepted'))
 sys.exit(state!='passed')
def solid(row,source):
 """The published solid sweep round the non-planar path against the ODE frame and the same closing rule."""
 out=dict(stem=row['stem'],agrees=False)
 if not row['accepted']:return dict(out,failure=row['error'])
 frozen=R.profile;a,b=.4,.3;quarter=[[(a,0),(a,b),(0,b)],[(0,b),(-a,b),(-a,0)],[(-a,0),(-a,-b),(0,-b)],[(0,-b),(a,-b),(a,0)]]
 try:
  R.profile=lambda name,u:R.conic(quarter[int(name)],[1,R.H,1],u) if name in'0123' else frozen(name,u)
  sweeps=[R.Sweep(dict(path='spatial',profile=str(i),twist=[0.],law=[1.],reverse=row['reverse'])) for i in range(4)];want=sum(s.area(40) for s in sweeps);u,t=np.meshgrid(G,G,indexing='ij')
  def ring(u):
   k=np.minimum((4*u).astype(int),3);p=np.zeros((33,33,3))
   for i,s in enumerate(sweeps):p[k==i]=s(4*u[k==i]-i,t[k==i])[0]
   return p
  wanted=(ring(u),ring(1-u)) # the solid may run its section either way
 finally:R.profile=frozen
 got=np.array(json.loads((source/f"{row['stem']}-native.json").read_text())['faces'][0]['points']).reshape(33,33,3);error=min(float(np.linalg.norm(got-p,axis=-1).max()) for p in wanted);area=[]
 for x in('Ap214','Ap242'):q=R.GProp_GProps();R.BRepGProp.SurfaceProperties_s(read(source/f"{row['stem']}-{x}.step"),q,1e-12,False);area.append(abs(q.Mass()/want-1))
 return dict(out,agrees=error<POSITION and max(area)<AREA,position_error=error,occt_relative_area_error=max(area))
if __name__=='__main__':main()
