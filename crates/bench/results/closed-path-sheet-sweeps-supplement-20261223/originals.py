"""Index of the original misses and sliver files, read back from the pinned raw archive.
argv: archive, fresh scratch directory. Every missed file is measured again by the original OCCT call with
only Eps tightened. A miss stays a miss: nothing here accepts or replaces one."""
import collections,hashlib,json,sys,tarfile
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from nonplanar import FROZEN,R,sha
TOP='forge-closed-path-sweeps/';EPS=(1e-12,1e-13,1e-14,1e-15,1e-16)
def ladder(job):
 path,want=job;r=R.STEPControl_Reader();assert r.ReadFile(str(path))==R.IFSelect_RetDone;r.SetSystemLengthUnit(1000.);r.TransferRoots();s=r.OneShape();out=[]
 for e in EPS:g=R.GProp_GProps();x=R.BRepGProp.SurfaceProperties_s(s,g,e,False);out.append(dict(eps=e,reported_error=x,relative_area_error=abs(g.Mass()/want-1)))
 return out
def main():
 archive=Path(sys.argv[1]);scratch=Path(sys.argv[2]);scratch.mkdir(parents=True);pin=json.loads((FROZEN/'freeze.json').read_text())['raw_archive'];assert sha(archive)==pin['sha256'],'archive changed'
 tar=tarfile.open(archive);wanted={};read=lambda n:tar.extractfile(TOP+n).read();groups=[]
 for run,select,what in(('native-0',lambda e:"area budget" in e.get('failure',''),'one-span S profile, and rounded halves'),('final-0',lambda e:"area budget" in e.get('failure',''),'rounded halves with spans near 1e-10'),('native-2',lambda e:"normal budget" in e.get('failure',''),'sliver span of 4e-16 at an end')):
  report=json.loads(read(f'{run}/out/referee.json'));hits=[e for e in report['results'] if select(e)];groups.append((run,what,report['script_sha256'],hits))
  for e in hits:
   for n in(f"{e['stem']}-Ap214.step",f"{e['stem']}-Ap242.step",f"{e['stem']}.x_t",f"{e['stem']}.samples.json"):wanted[TOP+f'{run}/out/{n}']=(run,n,report['artifact_sha256'].get(n))
 files={}
 for m in tar: # one pass, in archive order
  if m.name in wanted:
   run,n,then=wanted[m.name];data=tar.extractfile(m).read();h=hashlib.sha256(data).hexdigest();files[f'{run}/{n}']=dict(sha256=h,bytes=len(data),same_as_judged=h==then if then else None)
   if n.endswith('.step'):p=scratch/run;p.mkdir(exist_ok=True);(p/n).write_bytes(data)
 assert len(files)==len(wanted) and all(f['same_as_judged'] is not False for f in files.values())
 records=[]
 with ProcessPoolExecutor(4) as pool:
  for run,what,script,hits in groups:
   steps=pool.map(ladder,[(scratch/run/f"{e['stem']}-{e['schema']}.step",e['expected_area']) for e in hits])
   for e,l in zip(hits,steps):records.append(dict(run=run,what=what,referee_sha256=script,stem=e['stem'],schema=e['schema'],failure=e['failure'],original_relative_area_error=e['occt_relative_area_error'],normal_error=e.get('normal_error'),ladder=l))
 area=[r for r in records if 'area budget' in r['failure']];solved=[r for r in area if min(x['relative_area_error'] for x in r['ladder'])<R.AREA]
 kind=lambda r:(r['run'],'S profile' if '-bend-' in r['stem'] else 'arc profile','rounded' if r['stem'].startswith('rounded') else 'smooth',r['failure'])
 summary=[dict(run=k[0],profile=k[1],path=k[2],failure=k[3],records=len(v),original=max(x['original_relative_area_error'] for x in v),best_with_tighter_eps=min(min(y['relative_area_error'] for y in x['ladder']) for x in v)) for k,v in sorted({k:[r for r in records if kind(r)==k] for k in map(kind,records)}.items())]
 assert all(abs(r['ladder'][0]['relative_area_error']-r['original_relative_area_error'])<1e-12 for r in records),'original values not reproduced'
 result=dict(archive=pin,script_sha256=sha(__file__),missed_records=len(records),area_misses=len(area),area_misses_resolved_by_tighter_eps=len(solved),verdict='every record remains a miss',summary=summary,files=dict(sorted(files.items())),records=records);(scratch/'originals.json').write_text(json.dumps(result,indent=1)+'\n')
 print('RESULT',len(records),'missed records,',len(files),'files, area misses resolved by a tighter Eps:',len(solved),'of',len(area))
 for x in summary:print(json.dumps(x))
if __name__=='__main__':main()
