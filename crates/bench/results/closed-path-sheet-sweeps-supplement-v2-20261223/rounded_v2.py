"""Version 2 of the gate for rings round a rounded rectangle. argv: output directory of
closed_path_sheet_supplement, fresh scratch directory, then prerequisite|candidate.
Judge, budgets and shapes are version 1's. New here: genuine schemas, a header check behind every record,
exact record counts, and kernel targets that no candidate verdict can leave out."""
import collections,json,sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
import numpy as np
from writer import N,V1,sha,tally,tree
import rounded as B # version 1; it calls N.write
from headers import check
SEEN=('kernel, native','kernel, Ap214','kernel, Ap242','kernel, xt','original OCCT, Ap214','original OCCT, Ap242')
# Every group with its exact number of records. Required in both phases, in the candidate phase only, or never.
ALWAYS={('kernel','pieces'):48,('kernel','halves'):24,('OCCT ring','accept'):16,('OCCT pipe','arc'):8,('OCCT ring','refuse'):44,('altered kernel record','refuse'):56}
TARGETS={('kernel','target'):48};MISSES={('OCCT pipe','bend'):8}
def one(job):
 row,source,scratch=job;assert N.write.__module__=='writer';out=[]
 for x in B.one(job):
  if x['seen_by']=='kernel':out+=[dict(x,seen_by=s) for s in SEEN];continue # one refusal, six missing readings
  schema=x['seen_by'].split(', ')[-1]
  if schema in('Ap214','Ap242'):
   p=source/f"{x['stem']}-{schema}.step" if x['group']=='kernel' else scratch/x['group'].replace(' ','-')/x['stem']/f"{x['stem']}-{schema}.step";x.update(file_schema=check(p),file_sha256=sha(p))
  out.append(x)
 return out
def main():
 B.strict();source=Path(sys.argv[1]);scratch=Path(sys.argv[2]);phase=sys.argv[3];assert phase in('prerequisite','candidate');scratch.mkdir(parents=True)
 pins=json.loads((B.FROZEN/'freeze.json').read_text());assert all(sha(B.HERE.parents[3]/p)==h for p,h in pins['files'].items() if p.endswith('.py')),'frozen gate changed'
 rows=json.loads((source/'cases.json').read_text());assert collections.Counter(r['kind'] for r in rows)=={'target':8,'pieces':8,'halves':4,'solid':6}
 with ProcessPoolExecutor(4,initializer=B.strict) as pool:results=[x for part in pool.map(one,[(r,source,scratch) for r in rows if r['kind']!='solid']) for x in part]
 groups=collections.defaultdict(lambda:[0,0])
 for x in results:groups[B.label(x)][0]+=x['as_expected'];groups[B.label(x)][1]+=1
 full=lambda want:all(groups[g]==[n,n] for g,n in want.items());sizes={g:v[1] for g,v in groups.items()}=={**ALWAYS,**TARGETS,**MISSES}
 files=dict(kernel=tree(source),occt=tree(scratch));assert all(x['file_schema']==x['seen_by'].split(', ')[-1] for x in results if 'file_schema' in x)
 prerequisites=sizes and full(ALWAYS);targets=full(TARGETS);ok=prerequisites and (phase=='prerequisite' or targets);name=' / '.join
 old={(x['group'],x['kind'],x['stem'],x['seen_by']):x['accepted'] for x in json.loads((V1/'results/rounded.json').read_text())['results']};both=[(x,old[k]) for x in results for k in[(x['group'],x['kind'],x['stem'],x['seen_by'])] if k in old]
 report=dict(version=2,phase=phase,state='passed' if ok else 'failed',prerequisites_met=prerequisites,candidate_accepted=prerequisites and targets,kernel_targets=groups['kernel','target'],original_misses_kept={name(g):groups[g] for g in MISSES},as_expected={name(g):v for g,v in groups.items()},records_with_file_schema=dict(collections.Counter((x['group'].split()[0]+' file, '+x['file_schema']) for x in results if 'file_schema' in x)),files_by_file_schema={k:tally(v) for k,v in files.items()},verdicts_changed_from_v1=[sum(x['accepted']!=v for x,v in both),len(both)],
  budgets=dict(area=B.AREA,position=B.POSITION,native_position=B.NATIVE_POSITION,normal=B.NORMAL),ocp=B.R.OCP.__version__,sources={p.name:sha(p) for p in(Path(__file__),Path(__file__).with_name('writer.py'),Path(__file__).with_name('headers.py'),V1/'rounded.py',V1/'nonplanar.py',B.FROZEN/'referee.py')},results=results,files=files)
 (scratch/'rounded-v2.json').write_text(json.dumps(report,indent=1)+'\n');print('RESULT V2',json.dumps({k:v for k,v in report.items() if k not in('results','files')},indent=1))
 for x in results:print('OK ' if x['as_expected'] else 'MISS' if B.label(x) in MISSES else 'OPEN' if B.label(x) in TARGETS else 'BAD',x['group'],'|',x['kind'],'|',x['stem'],'|',x['seen_by'],'|',x.get('file_schema','no STEP file'),'|',x.get('failure','accepted'))
 sys.exit(not ok)
if __name__=='__main__':main()
