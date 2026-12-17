from pathlib import Path
import ast,os,subprocess,hashlib,json,time,re,collections,sys
root=Path('/tmp/openkernel-fan-seam-final');os.chdir(root)

def require_disk_headroom(extra_bytes=512*1024**2):
 import shutil
 free=shutil.disk_usage(root).free
 if free <= 20*1024**3 + extra_bytes:
  raise SystemExit(f'DISK FLOOR: {free/1024**3:.3f} GiB free; require strictly more than 20 GiB plus {extra_bytes/1024**2:.1f} MiB launch/copy headroom. Preserve receipts; do not retry until headroom is restored.')

phase=sys.argv[1];start=int(sys.argv[2]);stop=int(sys.argv[3])
assert phase in ['previous-remaining-mixed','previous-remaining-convex','fresh-mixed','fresh-convex','round2','discovery','confirmation','prior-scoped','prior-earlier','previous-mixed','previous-convex','previous-transition-mixed','previous-transition-convex','previous-coupled-mixed','previous-coupled-convex','previous-second-mixed','previous-second-convex']
meta=json.loads((root/'.referee/seam-regression-binaries/binaries.json').read_text())
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def save(p,d):Path(p).write_text(json.dumps(d,indent=2)+'\n')
assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==meta['validation']['candidate']
assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
for b in meta['binaries'].values():assert sha(b['path'])==b['sha256']
env=dict(os.environ)
# Exactly the prior evaluator and thresholds. Never retune the candidate after this opens.
tree=ast.parse(Path('/tmp/forge-holdout-measure.py').read_text());fn=next(n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name=='evaluate');exec(compile(ast.Module(body=[fn],type_ignores=[]),'original-evaluator','exec'),globals())
if phase.startswith('fresh-'):
 receipt=root/'crates/bench/results/randomized-seam-regression-fans-20261217';assert sha(receipt/'plan.json')==meta['fresh_plan_sha256']==(receipt/'plan.sha256').read_text().split()[0];cases=json.loads((receipt/'plan.json').read_text())[phase.split('-')[1]]
elif phase.startswith('previous-remaining-'):
 receipt=root/'crates/bench/results/randomized-remaining-fans-20261217';cases=json.loads((receipt/'plan.json').read_text())[phase.rsplit('-',1)[1]]
elif phase.startswith('previous-second-'):
 receipt=root/'crates/bench/results/randomized-second-fans-20261217';cases=json.loads((receipt/'plan.json').read_text())[phase.rsplit('-',1)[1]]
elif phase.startswith('previous-coupled-'):
 receipt=root/'crates/bench/results/randomized-coupled-fans-20261217';cases=json.loads((receipt/'plan.json').read_text())[phase.rsplit('-',1)[1]]
elif phase.startswith('previous-transition-'):
 receipt=root/'crates/bench/results/randomized-transition-fans-20261217';cases=json.loads((receipt/'plan.json').read_text())[phase.rsplit('-',1)[1]]
elif phase.startswith('previous-'):
 receipt=root/'crates/bench/results/randomized-mixed-fans-20261217';cases=json.loads((receipt/'plan.json').read_text())[phase.split('-')[1]]
elif phase=='round2':
 receipt=root/'crates/bench/results/randomized-fan-round2-20261217';cases=json.loads((receipt/'plan.json').read_text())['confirmation']
elif phase in ['discovery','confirmation']:
 receipt=root/'crates/bench/results/randomized-fan-holdout-20261217';cases=json.loads((receipt/'plan.json').read_text())[phase]
else:
 receipt=root/'crates/bench/results/randomized-fan-holdout-20261217';filename='scoped-confirmation-plan.json' if phase=='prior-scoped' else 'previous-rebase-confirmation-plan.json';cases=json.loads((receipt/filename).read_text())['cases']
out=root/'.referee'/('seam-regression-'+phase);out.mkdir(parents=True,exist_ok=True)
report=out/f'results-{start}-{stop}.json';data=json.loads(report.read_text()) if report.exists() else dict(binaries=meta,plan_sha256=sha(receipt/'plan.json'),rows=[])
assert data['binaries']==meta
for c in cases[start:stop]:
 for key,b in meta['binaries'].items():
  prior=[r for r in data['rows'] if r['id']==c['id'] and r['binary']==key]
  if prior:assert len(prior)==1;continue
  require_disk_headroom()
  row=evaluate(Path(b['path']),c,key);row['binary']=key;data['rows'].append(row);save(report,data);print(phase,key,c['id'],row['status'],flush=True)
  require_disk_headroom(0)
print('RANGE COMPLETE',phase,start,stop,flush=True)
