from pathlib import Path
import os,subprocess,fcntl,json
root=Path('/tmp/openkernel-fan-transition-rebased');os.chdir(root)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
info=dict(candidate=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),base=subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip())
assert subprocess.check_output(['git','merge-base',info['candidate'],info['base']],text=True).strip()==info['base']
Path('/tmp/forge-transition-rebased-validation-base.json').write_text(json.dumps(info,indent=2))
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open('/tmp/forge-transition-rebased-source-gates.log','w',buffering=1) as log:
 fcntl.flock(lock,fcntl.LOCK_EX)
 for args in [['cargo','fmt','--all','--check'],['cargo','clippy','--workspace','--all-targets','--','-D','warnings'],['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings'],['cargo','test','--workspace','--all-features','--release'],['cargo','build','--workspace','--all-features','--release']]:
  print('RUN',args,file=log,flush=True);subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,check=True)
 log.write('FULL SOURCE GATES PASSED\n')
print('FULL SOURCE GATES PASSED',info,flush=True)
