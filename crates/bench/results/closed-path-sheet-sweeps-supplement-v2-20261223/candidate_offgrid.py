"""Positions and oriented normals between the frozen gate's samples, required of every smooth ring a candidate makes.
argv: output of closed_path_sheet_offgrid, output of the frozen fixture from the same build, fresh scratch
directory, then prerequisite|candidate.
The frozen gate samples at multiples of 1/64, points a fit may go through exactly. Here nothing but the two
ends is shared with it. Reference, parameter correspondence and budgets are the frozen gate's own.
Samples are dense, not whole-surface proofs."""
import collections,json,math,sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
from writer import N,R,sha,tally,tree,write
from headers import check
from OCP.BRep import BRep_Tool
from OCP.BRepBuilderAPI import BRepBuilderAPI_MakeFace
from OCP.Geom import Geom_BSplineSurface
from OCP.TColStd import TColStd_Array1OfInteger,TColStd_Array1OfReal,TColStd_Array2OfReal
from OCP.TColgp import TColgp_Array2OfPnt
from OCP.TopoDS import TopoDS
from OCP.gp import gp_Pnt,gp_Vec
FROZEN=N.FROZEN;between=lambda n:np.r_[0.,(np.arange(n)+.382)/n,1.];NATIVE,OCCT=between(47),between(97)
READERS=('native','Ap214','Ap242','xt');SCHEMAS=('Ap214','Ap242')
# Exact number of records in every group; targets count only as accepted, in either phase.
ALWAYS={'kernel control':432,'OCCT ring':72,'synthetic native record':72,'wrong OCCT ring':144,'frozen gate on hidden bumps':72,'altered kernel record':144};TARGETS=216
def compare(P,M,across,row,G,position):
 """Raises on the first unmet budget; returns the measurements."""
 s=R.sweep(R.key(row));u,t=np.meshgrid(G,s.a+(s.b-s.a)*G,indexing='ij');p,a,b=s(u,t);n=R.unit(np.cross(a,b));p=p*row['scale']
 if row['pose']:p,n=np.einsum('ijk,kl->ijl',p,R.POSE)+R.OFFSET,np.einsum('ijk,kl->ijl',n,R.POSE)
 if across:p,n=p.swapaxes(0,1),n.swapaxes(0,1) # either chart direction may follow the path
 out=dict(position_error=float(np.linalg.norm(P-p,axis=-1).max()),normal_error=float(np.linalg.norm(M-n,axis=-1).max()))
 if not out['position_error']<position:raise AssertionError(f"position budget: {out['position_error']:.3e}, normal {out['normal_error']:.3e}")
 if not out['normal_error']<R.NORMAL:raise AssertionError(f"normal budget: {out['normal_error']:.3e}, position {out['position_error']:.3e}")
 return out
def native(path):
 a=np.fromfile(path,'<f8').reshape(49,49,6);P,M=a[...,:3],a[...,3:];ends=[float(np.abs(x-y).max()) for x,y in((P[0],P[-1]),(P[:,0],P[:,-1]))]
 return P,M,ends[0]<R.NATIVE_POSITION<=ends[1]
def occt(path):
 check(path);r=R.STEPControl_Reader();assert r.ReadFile(str(path))==R.IFSelect_RetDone,'STEP read failed';r.SetSystemLengthUnit(1000.);assert r.TransferRoots()>0,'no STEP root transferred'
 faces=R.entities(r.OneShape(),R.TopAbs_FACE);assert len(faces)==1,f'{len(faces)} faces';f=TopoDS.Face_s(faces[0]);s=BRep_Tool.Surface_s(f);u0,u1,v0,v1=R.BRepTools.UVBounds_s(f);flip=-1. if f.Orientation()==R.TopAbs_REVERSED else 1.;p,a,b=gp_Pnt(),gp_Vec(),gp_Vec();n=len(OCCT);P=np.zeros((n,n,3));M=np.zeros((n,n,3))
 for i,x in enumerate(OCCT):
  for j,y in enumerate(OCCT):s.D1(float(u0+(u1-u0)*x),float(v0+(v1-v0)*y),p,a,b);c=a.Crossed(b);P[i,j]=p.X(),p.Y(),p.Z();M[i,j]=c.X(),c.Y(),c.Z()
 return P,flip*R.unit(M),s.IsUClosed() and not s.IsVClosed()
def attempt(call):
 try:return dict(accepted=True,**call())
 except AssertionError as x:return dict(accepted=False,failure=str(x))
def ring(row,cells=80,n=8,bump=None):
 """An original OCCT ring for any smooth target: exact rails of the profile's control points in a frame written
 apart from the frozen one, closed form for plane paths and torsion quadrature for the other."""
 rev=row['reverse'];path=R.Path3(row['path']);torsion=N.Torsion(rev) if row['path']=='spatial' else None;q,w,uk,um,ud=N.section(row['profile']);law=lambda c,t:sum(math.comb(len(c)-1,j)*v*t**j*(1-t)**(len(c)-1-j) for j,v in enumerate(c))
 def rails(t,k):
  if torsion:p,X,Y=torsion.frame(t,k*80//cells,lambda t:t)
  else:
   p,d,_=path(1-t if rev else t);d=-d if rev else d;out=np.stack([d[:,1],-d[:,0],0*t],1)/np.hypot(d[:,0],d[:,1])[:,None] # tangent times the plane's normal
   a=law(row['twist'],t)[:,None];g=law(row['law'],t)[:,None];X,Y=g*(np.cos(a)*R.Z+np.sin(a)*out),g*(np.cos(a)*out-np.sin(a)*R.Z)
  lift=0. if bump is None else bump(t,k)[:,None]*R.Z
  return np.stack([p+X*u+Y*v+lift for u,v in q])
 x=(1-np.cos(np.pi*(np.arange(n+1)+.5)/(n+1)))/2;B=lambda s:np.array([[math.comb(n,j)*a**j*(1-a)**(n-j) for j in range(n+1)] for a in s]);inverse=np.linalg.inv(B(x));y=np.linspace(0,1,13);rows=[];fit=0.
 for k in range(cells):
  c=np.einsum('ij,ajk->aik',inverse,rails((k+x)/cells,k));fit=max(fit,float(np.abs(np.einsum('ij,ajk->aik',B(y),c)-rails((k+y)/cells,k)).max()))
  if rows:c[:,0]=(rows[-1][:,-1]+c[:,0])/2;rows[-1]=rows[-1][:,:-1]
  rows.append(c)
 poles=np.concatenate(rows,1);assert np.abs(poles[:,0]-poles[:,-1]).max()<1e-9;poles[:,-1]=poles[:,0];A=TColgp_Array2OfPnt(1,len(q),1,poles.shape[1]);W=TColStd_Array2OfReal(1,len(q),1,poles.shape[1])
 for i in range(len(q)):
  for j in range(poles.shape[1]):A.SetValue(i+1,j+1,N.P(poles[i,j]));W.SetValue(i+1,j+1,w[i])
 def arrays(k,m):
  a,b=TColStd_Array1OfReal(1,len(k)),TColStd_Array1OfInteger(1,len(k))
  for i,(v,z) in enumerate(zip(k,m)):a.SetValue(i+1,float(v));b.SetValue(i+1,z)
  return a,b
 (a,b),(c,d)=arrays(uk,um),arrays(np.arange(cells+1)/cells,[n+1]+[n]*(cells-1)+[n+1]);s=Geom_BSplineSurface(A,W,a,c,b,d,ud,n,False,False)
 assert all(s.RemoveVKnot(i,n-1,1e-9) for i in range(2,cells+1)),'a joint without one slope';return BRepBuilderAPI_MakeFace(s,1e-7).Face(),fit
def wide(t,k):
 """Lifts of 5e-6 that vanish with their slope at every multiple of 1/64."""
 s=t*64-k//5;return (-1)**(k//5)*5e-6*16*s**2*(1-s)**2
def narrow(t,k):
 """Lifts of 9e-7, inside the position budget, in the middle fifth of each cell: only normals show them."""
 s=t*320-k;return ((-1)**(k//5)*9e-7*16*s**2*(1-s)**2)*(k%5==2)
def one(job):
 """Every record that belongs to one line of cases.json."""
 row,source,frozen,scratch=job;np.seterr(**N.STRICT);results=[];stem=row['stem'];target=row['kind']=='target'
 def add(group,kind,seen,want,r,reason='',**kw):results.append(dict(group=group,kind=kind,stem=stem,path=row['path'],seen_by=seen,expected='accept' if want else 'refuse',as_expected=r['accepted']==want and (want or reason in r['failure']),**kw,**r))
 files=[f'{stem}-Ap214.step',f'{stem}-Ap242.step',f'{stem}.x_t']
 def tied(call): # the files judged here are the very files the frozen gate judges
  assert row['accepted'],'native refusal: '+row.get('error','');assert row['export_error'] is None,'native exchange: '+str(row['export_error'])
  for f in files:assert (frozen/f).is_file() and sha(source/f)==sha(frozen/f),'not the file the frozen fixture made: '+f
  return call()
 group='kernel target' if target else 'kernel control'
 for x in READERS:add(group,'',f'kernel, {x}',True,attempt(lambda:tied(lambda:compare(*native(source/f'{stem}-{x}.f64'),row,NATIVE,R.NATIVE_POSITION))))
 for x in SCHEMAS:add(group,'',f'original OCCT, {x}',True,attempt(lambda:tied(lambda:compare(*occt(source/f'{stem}-{x}.step'),row,OCCT,R.POSITION))),**(dict(file_schema=check(source/f'{stem}-{x}.step')) if row['accepted'] else {}))
 if target: # what the gate must be able to accept and to refuse
  def offer(group,kind,shape,want,reason='',shift=0.,**kw):
   folder=scratch/group.replace(' ','-')/(kind or 'ring')/stem;folder.mkdir(parents=True);write(shape,folder,row,shift)
   for x in SCHEMAS:
    f=folder/f'{stem}-{x}.step';add(group,kind,f'original OCCT, {x}',want,attempt(lambda:compare(*occt(f),row,OCCT,R.POSITION)),reason,file_schema=check(f),file_sha256=sha(f),**kw)
   return folder
  made,fit=ring(row);offer('OCCT ring','',made,True,rail_fit=fit);s=R.sweep(R.key(row));u,t=np.meshgrid(NATIVE,NATIVE,indexing='ij');p,a,b=s(u,t);n=R.unit(np.cross(a,b));p=p*row['scale']
  if row['pose']:p,n=np.einsum('ijk,kl->ijl',p,R.POSE)+R.OFFSET,np.einsum('ijk,kl->ijl',n,R.POSE)
  for kind,P,M in(('profile first',p,n),('path first',p.swapaxes(0,1),n.swapaxes(0,1))):f=scratch/f'synthetic-{kind[:7].strip()}-{stem}.f64';np.concatenate([P,M],-1).astype('<f8').tofile(f);add('synthetic native record',kind,'the reference itself: gate mechanics only',True,attempt(lambda:compare(*native(f),row,NATIVE,R.NATIVE_POSITION)))
  if row['scale']==1.:
   offer('wrong OCCT ring','reversed',made.Reversed(),False,'normal budget');offer('wrong OCCT ring','moved by 1e-5',made,False,'position budget',1e-5);area=s.area(40)
   for kind,lift,reason in(('wide bumps of 5e-6',wide,'position budget'),('narrow bumps of 9e-7',narrow,'normal budget')):
    folder=offer('wrong OCCT ring',kind,ring(row,320,5,lift)[0],False,reason);g=N.frozen(R.expected,row)[0];(folder/f'{stem}.samples.json').write_text(json.dumps(g.reshape(-1,3).tolist()))
    for e in N.frozen(R.judge,folder,dict(row,problems=0,accepted=True,native_area=area,exchange_error=None),area):add('frozen gate on hidden bumps',kind,'frozen gate, '+e['schema'],True,{k:e[k] for k in('accepted','failure','position_error','normal_error','occt_relative_area_error') if k in e})
 elif row['accepted'] and row['scale']==1.: # one fault put into the record of a real kernel body
  base=native(source/f'{stem}-native.f64')
  def point(P,M):P[23,23]+=3e-9/math.sqrt(3)
  def normal(P,M):t=np.cross(M[23,23],P[24,23]-P[22,23]);M[23,23]+=2e-5*t/np.linalg.norm(t)
  def side(P,M):M*=-1
  def backwards(P,M):P[:]=P[:,::-1].copy()
  for f,why in((point,'position'),(normal,'normal'),(side,'normal'),(backwards,'position')):P,M,c=base[0].copy(),base[1].copy(),base[2];f(P,M);add('altered kernel record',f.__name__,'kernel, altered',False,attempt(lambda:compare(P,M,c,row,NATIVE,R.NATIVE_POSITION)),why)
 return results
def main():
 source,frozen,scratch=map(Path,sys.argv[1:4]);phase=sys.argv[4];assert phase in('prerequisite','candidate');scratch.mkdir(parents=True)
 freeze=json.loads((FROZEN/'freeze.json').read_text());assert all(sha(N.HERE.parents[3]/p)==h for p,h in freeze['files'].items() if p.endswith('.py')),'frozen gate changed'
 rows=json.loads((source/'cases.json').read_text());fields=('kind','part','path','profile','twist','law','scale','reverse','pose');theirs={r['stem']:[r[k] for k in fields] for r in json.loads((frozen/'cases.json').read_text())}
 assert collections.Counter(r['kind'] for r in rows)=={'target':36,'part':72} and len({r['stem'] for r in rows})==108 and all(theirs[r['stem']]==[r[k] for k in fields] for r in rows),'not the frozen cases'
 pinned=[f"{r['stem']}{x}" for r in rows if r['kind']=='part' for x in('-Ap214.step','-Ap242.step','.x_t')];same=sum((source/f).is_file() and sha(source/f)==freeze['baseline'][f] for f in pinned)
 with ProcessPoolExecutor(4) as pool:results=[x for part in pool.map(one,[(r,source,frozen,scratch) for r in sorted(rows,key=lambda r:(r['kind']!='target',-r['scale']))]) for x in part]
 groups=collections.OrderedDict()
 for x in results:v=groups.setdefault(x['group'],[0,0]);v[0]+=x['as_expected'];v[1]+=1
 sizes={g:v[1] for g,v in groups.items()}=={**ALWAYS,'kernel target':TARGETS};prerequisites=sizes and all(groups[g]==[n,n] for g,n in ALWAYS.items()) and (phase=='candidate' or same==len(pinned))
 targets=groups['kernel target']==[TARGETS]*2;ok=prerequisites and (phase=='prerequisite' or targets);files=dict(kernel=tree(source),occt=tree(scratch))
 worst=lambda g,s='':{k:max((x[k] for x in results if x['group']==g and s in x['seen_by'] and x['accepted'] and k in x),default=None) for k in('position_error','normal_error')}
 report=dict(version=1,phase=phase,state='passed' if ok else 'failed',prerequisites_met=prerequisites,candidate_accepted=prerequisites and targets,kernel_targets=groups['kernel target'],as_expected=groups,by_kind={f'{g} / {k}':[sum(x['as_expected'] for x in results if (x['group'],x['kind'])==(g,k)),sum((x['group'],x['kind'])==(g,k) for x in results)] for g,k in dict.fromkeys((x['group'],x['kind']) for x in results) if k},control_files_identical_to_frozen_baseline=[same,len(pinned)],files_by_file_schema={k:tally(v) for k,v in files.items()},
  largest={'kernel controls, kernel readers':worst('kernel control','kernel'),'kernel controls, original OCCT':worst('kernel control','OCCT'),'OCCT rings':worst('OCCT ring'),'hidden bumps as the frozen gate sees them':worst('frozen gate on hidden bumps')},samples=dict(kernel=[len(NATIVE)]*2,occt=[len(OCCT)]*2),budgets=dict(position=R.POSITION,native_position=R.NATIVE_POSITION,normal=R.NORMAL),ocp=R.OCP.__version__,sources={p.name:sha(p) for p in(Path(__file__),Path(__file__).with_name('writer.py'),Path(__file__).with_name('headers.py'),N.HERE/'nonplanar.py',FROZEN/'referee.py')},results=results,files=files)
 (scratch/'candidate-offgrid.json').write_text(json.dumps(report,indent=1)+'\n');print('RESULT',json.dumps({k:v for k,v in report.items() if k not in('results','files')},indent=1))
 for x in results:print('OK ' if x['as_expected'] else 'OPEN' if x['group']=='kernel target' else 'BAD',x['group'],'|',x['kind'],'|',x['stem'],'|',x['seen_by'],'|',x.get('file_schema','no STEP file'),'|',x.get('failure',f"position {x.get('position_error',9):.2e} normal {x.get('normal_error',9):.2e}"))
 sys.exit(not ok)
if __name__=='__main__':main()
