from pathlib import Path
import subprocess,fcntl,os,json
root=Path('/tmp/openkernel-fan-holdout');os.chdir(root)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open('/tmp/forge-holdout-source-gates.log','w',buffering=1) as log:
 fcntl.flock(lock,fcntl.LOCK_EX)
 def run(args,timeout=1000):
  print('RUN',args,file=log,flush=True);return subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True,timeout=timeout)
 assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
 run(['git','fetch','origin']);base=subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip();run(['git','rebase',base])
 info={'base':base,'candidate':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()};Path('/tmp/forge-holdout-validation-base.json').write_text(json.dumps(info,indent=2))
 run(['cargo','fmt','--all','--','--check'])
 run(['cargo','clippy','--locked','--workspace','--all-targets','--','-D','warnings'])
 run(['cargo','clippy','--locked','--workspace','--all-targets','--all-features','--','-D','warnings'])
 run(['cargo','test','--release','--locked','--workspace','--all-features'],1800)
 run(['cargo','build','--release','--locked','--workspace','--all-features'])
 print('FULL SOURCE GATES PASSED; untouched confirmation, discovery replay and existing controls still required',file=log,flush=True)

print('FULL SOURCE GATES PASSED after upstream integration')
