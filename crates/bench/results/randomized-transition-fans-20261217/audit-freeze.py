from pathlib import Path
import os,subprocess,fcntl,hashlib,json,shutil
root=Path('/tmp/openkernel-fan-transition-rebased');os.chdir(root)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
# The source gate owns this lock first. Do not open any confirmation inputs until it passes.
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX)
 assert 'FULL SOURCE GATES PASSED' in Path('/tmp/forge-transition-rebased-source-gates.log').read_text()
 info=json.loads(Path('/tmp/forge-transition-rebased-validation-base.json').read_text())
 assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==info['candidate']
 assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
 out=root/'.referee/transition-binaries';out.mkdir(parents=True,exist_ok=True)
 baseline=info['base'];base=Path('/tmp/openkernel-transition-baseline-'+baseline[:8])
 if not base.exists():subprocess.run(['git','worktree','add','--detach',str(base),baseline],check=True)
 assert subprocess.check_output(['git','-C',str(base),'rev-parse','HEAD'],text=True).strip()==baseline
 template=(root/'crates/bench/results/randomized-fan-holdout-20261217/Cargo.toml').read_text()
 binaries={}
 for key,tree in [('candidate',root),('baseline',base)]:
  project=Path('/tmp/ok-transition-rebased-holdout-'+key);project.mkdir(exist_ok=True);manifest=template
  for crate in ['math','geom','topo','model','step']:manifest=manifest.replace('../../../../crates/'+crate,str(tree/'crates'/crate))
  manifest=manifest.replace('../../../../xt',str(tree/'xt'))
  (project/'Cargo.toml').write_text(manifest);shutil.copy2(root/'crates/bench/results/randomized-fan-holdout-20261217/probe.rs',project/'probe.rs')
  target=env['CARGO_TARGET_DIR'] if key=='candidate' else str(root/'.referee'/('target-baseline-'+baseline[:8]))
  subprocess.run(['cargo','build','--release','--offline','--manifest-path',str(project/'Cargo.toml')],env=dict(env,CARGO_TARGET_DIR=target),check=True)
  dest=out/(key+'-frozen');assert not dest.exists();shutil.copy2(Path(target)/'release/openkernel-holdout-probe',dest)
  binaries[key]=dict(path=str(dest),sha256=sha(dest),commit=info['candidate'] if key=='candidate' else baseline)
 (out/'binaries.json').write_text(json.dumps(dict(validation=info,binaries=binaries,fresh_plan_sha256=sha(root/'crates/bench/results/randomized-transition-fans-20261217/plan.json')),indent=2)+'\n')
print('MIXED HOLDOUT BINARIES FROZEN',flush=True)
subprocess.run(['python3','/tmp/forge-transition-rebased-controls.py','freeze'],check=True)
print('ALL MIXED BINARIES FROZEN',flush=True)
