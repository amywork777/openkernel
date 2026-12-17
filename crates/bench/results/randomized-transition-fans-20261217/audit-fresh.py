from pathlib import Path
import subprocess,concurrent.futures,json
root=Path('/tmp/openkernel-fan-transition-rebased')
assert (root/'.referee/transition-prior-pass.json').exists()
meta=json.loads((root/'.referee/transition-binaries/binaries.json').read_text())
assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['validation']['candidate']
subprocess.run(['git','fetch','origin','main'],cwd=root,check=True)
assert subprocess.check_output(['git','rev-parse','origin/main'],cwd=root,text=True).strip()==meta['validation']['base'],'Rebase required before replaying frozen confirmation'
jobs=[(p,i,min(i+6,n)) for p,n in [('fresh-mixed',24),('fresh-convex',12)] for i in range(0,n,6)]
def run(job):
 phase,start,stop=job
 p=Path('/tmp/forge-transition-rebased-job-'+phase+'-'+str(start)+'.log')
 with p.open('w') as log:
  code=subprocess.run(['python3','/tmp/forge-transition-rebased-evaluate.py',phase,str(start),str(stop)],stdout=log,stderr=subprocess.STDOUT).returncode
 print('FRESH JOB',job,'code',code,'log',p,flush=True)
 assert code==0,(job,p.read_text()[-2000:])
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
 for _ in pool.map(run,jobs):pass
subprocess.run(['python3','/tmp/forge-transition-rebased-summarize.py'],check=True)
print('ALL FRESH VALIDATION PASSED',flush=True)
