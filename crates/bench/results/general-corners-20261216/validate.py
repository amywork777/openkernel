import os,subprocess,fcntl,shutil,time
from pathlib import Path
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 print('Waiting for shared Cargo lock',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
 if shutil.disk_usage('.').free<10*1024**3:raise SystemExit('disk floor')
 env=dict(os.environ,CARGO_TARGET_DIR=str(Path('.referee/target-kernel-20261216').resolve()),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0')
 env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
 for args in [
 ['fmt','--all','--','--check'],
 ['clippy','--workspace','--all-targets','--','-D','warnings'],
 ['clippy','--workspace','--all-targets','--all-features','--','-D','warnings'],
 ['test','--workspace','--all-features','--release','--locked'],
 ]:
  print('RUN cargo '+' '.join(args),flush=True);subprocess.run(['cargo',*args],env=env,check=True)
 print('ALL GATES PASSED',flush=True)
