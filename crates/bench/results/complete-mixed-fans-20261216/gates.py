import os,subprocess,fcntl,shutil
from pathlib import Path
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 print('Waiting for shared Cargo lock',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
 assert shutil.disk_usage('.').free>20*1024**3
 env=dict(os.environ,CARGO_TARGET_DIR=str(Path('.referee/target-kernel-20261216').resolve()),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
 cmds=[['fmt','--all'],['fmt','--all','--','--check'],['clippy','--workspace','--all-targets','--locked','--','-D','warnings'],['clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings'],['test','--workspace','--release','--locked','--all-features'],['build','--release','--offline','--manifest-path','/tmp/openkernel-mixed-carriers/Cargo.toml']]
 for args in cmds:print('RUN cargo '+' '.join(args),flush=True);subprocess.run(['cargo',*args],env=env,check=True)
 print('FULL SOURCE GATES PASSED',flush=True)
 target=Path('.referee/mixed-frontier/forge-centre-gated');target.mkdir(exist_ok=True)
 shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-mixed-carriers',target/'frozen-01')
 (target/'source.patch').write_bytes(subprocess.check_output(['git','diff','HEAD','--','crates/model/src/blend.rs','crates/model/src/blend']))
 (target/'base.txt').write_bytes(subprocess.check_output(['git','rev-parse','HEAD']))
