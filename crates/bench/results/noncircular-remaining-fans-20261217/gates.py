import os,fcntl,subprocess,json,shutil
from pathlib import Path
root=Path('/tmp/openkernel-general-remaining');os.chdir(root)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open('/tmp/forge-remaining-source-gates.log','w',buffering=1) as log:
 fcntl.flock(lock,fcntl.LOCK_EX)
 assert shutil.disk_usage('.').free>18*1024**3
 def run(args,timeout=900):
  print('RUN',args,file=log,flush=True)
  subprocess.run(args,env=env,stdout=log,stderr=subprocess.STDOUT,timeout=timeout,check=True)
 run(['cargo','fmt','--all'])
 run(['cargo','test','--release','--locked','-p','openkernel-model','--test','noncircular_mixed_fans'])
 run(['cargo','test','--release','--locked','-p','openkernel-geom','--test','intersection_curvature'])
 run(['git','fetch','origin'])
 base=subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip()
 run(['git','rebase',base])
 Path('/tmp/forge-remaining-validation-base.json').write_text(json.dumps({'base':base,'candidate':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()},indent=2))
 run(['cargo','fmt','--all','--','--check'])
 run(['cargo','clippy','--locked','--workspace','--all-targets','--','-D','warnings'])
 run(['cargo','clippy','--locked','--workspace','--all-targets','--all-features','--','-D','warnings'])
 run(['cargo','test','--release','--locked','--workspace','--all-features'],1800)
 run(['cargo','build','--release','--locked','--workspace','--all-features'])
 print('FULL SOURCE GATES PASSED; REPLAY AND PUBLICATION STILL REQUIRED',file=log,flush=True)
print(Path('/tmp/forge-remaining-source-gates.log').read_text()[-16000:])
