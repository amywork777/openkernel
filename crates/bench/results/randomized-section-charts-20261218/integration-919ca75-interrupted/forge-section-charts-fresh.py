from pathlib import Path
import subprocess,concurrent.futures,json
root=Path('/tmp/openkernel-fillet-section-charts')
assert (root/'.referee/projection-prior-pass.json').exists()
meta=json.loads((root/'.referee/projection-binaries/binaries.json').read_text())
assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['validation']['candidate']
prior=json.loads((root/'.referee/projection-prior-pass.json').read_text());assert prior['validation']==meta['validation'] and prior['evaluated_cases']==552
for name in ['source-gates','surfacing-validation']:
 receipt=json.loads((root/'.referee/section-charts-validation'/(name+'.json')).read_text());assert receipt['status']=='pass'
 assert (receipt['source']['candidate'] if isinstance(receipt['source'],dict) else receipt['source'])==meta['validation']['candidate']
# The current published25-batch template explicitly runs this control.
# Require its exact commands and passed results; do not run it twice.
replay=json.loads((root/'.referee/section-charts-validation/surfacing-replay-plan.json').read_text())
commands=[x['command'] for x in replay['commands'] if x['batch']=='exchange_sweeps']
assert commands==[['cargo','run','-p','openkernel-bench','--release','--locked','--example','periodic_sheet_sweeps','--','.referee/periodic-sheet-sweeps'],['/usr/bin/python3','crates/bench/results/periodic-sheet-sweeps-20261217/referee.py']]
surfacing=json.loads((root/'.referee/section-charts-validation/surfacing-validation.json').read_text())
assert surfacing['status']=='pass' and surfacing['source']==meta['validation']['candidate']
for command in commands:assert len([s for s in surfacing['steps'] if s['command']==command and s['returncode']==0])==1
(root/'.referee/section-charts-validation/periodic-sweeps-supplement.json').write_text(json.dumps(dict(source=meta['validation']['candidate'],base=meta['validation']['base'],status='pass',commands=commands,evidence='surfacing-validation.json',reason='Explicit retained exchange_sweeps batch from the current published surfacing template; exact control already passed once.'),indent=2)+'\n')
subprocess.run(['git','fetch','origin','main'],cwd=root,check=True)
assert subprocess.check_output(['git','rev-parse','origin/main'],cwd=root,text=True).strip()==meta['validation']['base'],'Rebase required before replaying frozen confirmation'
jobs=[(p,i,min(i+6,n)) for p,n in [('fresh-mixed',24),('fresh-convex',12)] for i in range(0,n,6)]
def run(job):
 phase,start,stop=job
 p=Path('/tmp/forge-section-charts-job-'+phase+'-'+str(start)+'.log')
 with p.open('w') as log:
  code=subprocess.run(['python3','/tmp/forge-section-charts-evaluate.py',phase,str(start),str(stop)],stdout=log,stderr=subprocess.STDOUT).returncode
 print('FRESH JOB',job,'code',code,'log',p,flush=True)
 assert code==0,(job,p.read_text()[-2000:])
with concurrent.futures.ThreadPoolExecutor(max_workers=6) as pool:
 for _ in pool.map(run,jobs):pass
subprocess.run(['python3','/tmp/forge-section-charts-summarize.py'],check=True)
print('ALL FRESH VALIDATION PASSED',flush=True)
