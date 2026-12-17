import subprocess,concurrent.futures
jobs=[['controls','geometry'],['controls','imports']]
for phase,total in [('discovery',24),('confirmation',12),('prior-scoped',12),('prior-earlier',12),('round2',24),('previous-mixed',24),('previous-convex',12),('previous-transition-mixed',24),('previous-transition-convex',12),('previous-coupled-mixed',24),('previous-coupled-convex',12)]:
 for start in range(0,total,6):jobs.append(['evaluate',phase,str(start),str(start+6)])
def run(job):
 log='/tmp/forge-second-rebased-job-'+'-'.join(job)+'.log'
 with open(log,'w') as f:subprocess.run(['python3','/tmp/forge-second-rebased-'+job[0]+'.py']+job[1:],stdout=f,stderr=subprocess.STDOUT,check=True)
 print('PRIOR JOB PASS',job,flush=True)
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
 for result in pool.map(run,jobs):pass
print('ALL PRIOR REPLAYS PASS',flush=True)

from pathlib import Path
import json
root=Path('/tmp/openkernel-fan-second-rebased')
gains=[]
for phase,total in [('discovery',24),('confirmation',12),('prior-scoped',12),('prior-earlier',12),('round2',24),('previous-mixed',24),('previous-convex',12),('previous-transition-mixed',24),('previous-transition-convex',12),('previous-coupled-mixed',24),('previous-coupled-convex',12)]:
 rows=[r for p in (root/'.referee'/('second-'+phase)).glob('results-*.json') for r in json.loads(p.read_text())['rows']]
 assert len(rows)==total*2
 b={r['id']:r for r in rows if r['binary']=='baseline'};a={r['id']:r for r in rows if r['binary']=='candidate'}
 assert len(a)==len(b)==total and a.keys()==b.keys()
 assert all(a[i]['source_valid']==b[i]['source_valid'] for i in a)
 assert not [i for i in a if b[i]['status']=='pass' and a[i]['status']!='pass'],phase
 gain=[i for i in a if b[i]['status']!='pass' and a[i]['status']=='pass'];gains+=gain
 print('VERIFIED PRIOR',phase,'baseline',sum(r['status']=='pass' for r in b.values()),'candidate',sum(r['status']=='pass' for r in a.values()),'gains',gain,flush=True)
assert gains,'No validated gains'
(root/'.referee/second-prior-pass.json').write_text(json.dumps(dict(gains=gains)))
print('ALL PRIOR INTEGRATION REPLAYS PASSED. ORIGINAL FRESH RESULTS PRESERVED.',flush=True)
