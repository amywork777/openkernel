from pathlib import Path
import ast,subprocess,json,hashlib,shutil,os,fcntl,time,re,collections
root=Path('/tmp/openkernel-fan-holdout');os.chdir(root)
receipt=root/'crates/bench/results/randomized-fan-holdout-20261217'
out=root/'.referee/scoped-confirmation-20261217';out.mkdir(exist_ok=True)
info=json.loads(Path('/tmp/forge-holdout-validation-base.json').read_text())
assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==info['candidate']
env=dict(os.environ,CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def save(p,v):Path(p).write_text(json.dumps(v,indent=2)+'\n')
# Freeze new supports only after the scoped candidate is frozen, before running either binary.
if (out/'plan.json').exists():
 plan=json.loads((out/'plan.json').read_text());assert plan['candidate']==info['candidate'] and plan['baseline']==info['base'];assert sha(out/'plan.json')==(out/'plan.sha256').read_text().split()[0];cases=plan['cases'];print('RESUME_SAME_FROZEN_PLAN',sha(out/'plan.json'),flush=True)
else:
 generator=Path('/tmp/forge-make-holdout.py').read_text().split('plan=dict(',1)[0];g={};exec(generator,g)
 cases=g['make'](12,'scoped-confirmation')
 save(out/'plan.json',dict(seed=g['seed'],candidate=info['candidate'],baseline=info['base'],scope='New convex-only out-of-sample supports after the chart-API isolation fix; no resampling or tuning.',cases=cases))
 (out/'plan.sha256').write_text(sha(out/'plan.json')+'  plan.json\n')
 print('NEW_PLAN_FROZEN',sha(out/'plan.json'),flush=True)
base=root.parent/('openkernel-general-baseline-'+info['base'][:8])
project=Path('/tmp/ok-scoped-confirm-baseline');project.mkdir(exist_ok=True)
manifest=(receipt/'Cargo.toml').read_text()
for crate in ['math','geom','topo','model','step']:manifest=manifest.replace('../../../../crates/'+crate,str(base/'crates'/crate))
manifest=manifest.replace('../../../../xt',str(base/'xt'));(project/'Cargo.toml').write_text(manifest);shutil.copy2(receipt/'probe.rs',project/'probe.rs')
env['CARGO_TARGET_DIR']=str(root/'.referee'/('target-general-baseline-'+info['base'][:8]))
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX)
 subprocess.run(['cargo','build','--release','--offline','--manifest-path',str(project/'Cargo.toml')],env=env,check=True)
shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-holdout-probe',out/'baseline-frozen')
shutil.copy2(root/'.referee/randomized-fan-holdout-20261217/candidate-frozen',out/'candidate-frozen')
save(out/'binaries.json',{k:dict(commit=info['base'] if k=='baseline' else info['candidate'],sha256=sha(out/(k+'-frozen'))) for k in ['baseline','candidate']})
# Reuse the unchanged pre-registered native/exchange/OCCT evaluation function.
tree=ast.parse(Path('/tmp/forge-holdout-measure.py').read_text());fn=next(n for n in tree.body if isinstance(n,ast.FunctionDef) and n.name=='evaluate');exec(compile(ast.Module(body=[fn],type_ignores=[]),'original-evaluator','exec'),globals())
reports={k:[] for k in ['baseline','candidate']}
for c in cases:
 for key in ['baseline','candidate']:
  row=evaluate(out/(key+'-frozen'),c,key);reports[key].append(row);save(out/(key+'-results.json'),dict(rows=reports[key]));print(key,c['id'],row['status'],flush=True)
b={r['id']:r for r in reports['baseline']};a={r['id']:r for r in reports['candidate']}
regressions=[i for i in a if b[i]['status']=='pass' and a[i]['status']!='pass']
summary={k:dict(passed=sum(r['status']=='pass' for r in rows),total=len(rows),source_valid=sum(r['source_valid'] for r in rows),counts=dict(collections.Counter(r['status'] for r in rows))) for k,rows in reports.items()};summary['regressions']=regressions;save(out/'summary.json',summary)
assert not regressions,summary
assert all(a[i]['source_valid']==b[i]['source_valid'] for i in a)
print('FRESH_SCOPED_CONFIRMATION_PASS',json.dumps(summary),flush=True)

