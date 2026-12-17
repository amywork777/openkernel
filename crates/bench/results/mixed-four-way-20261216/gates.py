import os,subprocess,fcntl,shutil
from pathlib import Path
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 print('Waiting for shared Cargo lock',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
 assert shutil.disk_usage('.').free>10*1024**3
 env=dict(os.environ,CARGO_TARGET_DIR=str(Path('.referee/target-kernel-20261216').resolve()),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
 cmds=[['fmt','--all'],['fmt','--all','--','--check'],['clippy','--workspace','--all-targets','--locked','--','-D','warnings'],['clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings'],['test','--workspace','--release','--locked','--all-features']]
 for args in cmds:print('RUN cargo '+' '.join(args),flush=True);subprocess.run(['cargo',*args],env=env,check=True)
 print('FULL GATES PASSED',flush=True)
 subprocess.run(['cargo','build','--release','--offline','--manifest-path','/tmp/openkernel-mixed-carriers/Cargo.toml'],env=env,check=True)
 target=Path('.referee/intersection-recovery/mixed-reference/final38');target.mkdir(exist_ok=True)
 shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-mixed-carriers',target/'frozen-01')
 (target/'source.patch').write_bytes(subprocess.check_output(['git','diff','HEAD','--','crates/model/src/blend.rs','crates/model/src/blend','crates/model/tests/curved_network.rs']))
 shutil.copy2('crates/model/tests/mixed_four_way.rs',target/'mixed_four_way.rs')
 (target/'base.txt').write_bytes(subprocess.check_output(['git','rev-parse','HEAD']))
