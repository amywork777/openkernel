import os,subprocess,fcntl,shutil
from pathlib import Path
os.chdir('/Users/amyzhou/Desktop/Code/openkernel')
root=Path.cwd(); out=root/'.referee/mixed-frontier/forge-analytic-gated';out.mkdir(parents=True,exist_ok=True)
env=dict(os.environ,CARGO_TARGET_DIR=str(root/'.referee/target-analytic-aca7-source'),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',CARGO_PROFILE_DEV_DEBUG='0',CARGO_PROFILE_TEST_DEBUG='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
def run(args):
 print('RUN',*args,flush=True)
 assert shutil.disk_usage('.').free>20*1024**3
 subprocess.run(args,env=env,check=True)
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 print('Waiting shared Cargo lock',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
 for args in [['fmt','--all','--','--check'],['clippy','--workspace','--all-targets','--locked','--','-D','warnings'],['clippy','--workspace','--all-targets','--all-features','--locked','--','-D','warnings'],['test','--workspace','--release','--locked','--all-features']]:run(['cargo',*args])
 run(['cargo','build','--release','--offline','--manifest-path','/tmp/openkernel-mixed-carriers/Cargo.toml'])
 shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-mixed-carriers',out/'frozen-01')
 candidate=Path('/tmp/openkernel-analytic-candidate');(candidate/'src').mkdir(parents=True,exist_ok=True)
 (candidate/'Cargo.toml').write_text(Path('/tmp/openkernel-analytic-fans/Cargo.toml').read_text().replace('/tmp/openkernel-analytic-baseline',str(root)).replace('name="openkernel-analytic-fans"','name="openkernel-analytic-candidate"'))
 shutil.copy2('/tmp/openkernel-analytic-fans/src/main.rs',candidate/'src/main.rs')
 run(['cargo','build','--release','--offline','--manifest-path',str(candidate/'Cargo.toml')])
 shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-analytic-candidate',out/'analytic-frozen-01')
 (out/'base.txt').write_bytes(subprocess.check_output(['git','rev-parse','HEAD']))
 print('FULL SOURCE GATES PASSED',flush=True)
