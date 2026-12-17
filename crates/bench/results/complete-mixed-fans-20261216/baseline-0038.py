from pathlib import Path
import subprocess,os,fcntl,shutil,json
os.chdir('/Users/amyzhou/Desktop/Code/openkernel')
root=Path('.referee/mixed-frontier/forge-centre-gated');dest=root/'import-baseline0038';dest.mkdir(exist_ok=True)
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX);assert shutil.disk_usage('.').free>20*1024**3
 env=dict(os.environ,CARGO_TARGET_DIR=str(Path('.referee/target-kernel-20261216').resolve()),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
 subprocess.run(['cargo','build','--release','--offline','--manifest-path','/tmp/openkernel-import-booleans0038/Cargo.toml'],env=env,check=True)
 shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-import-booleans',dest/'frozen-01')
for name in ['plan.json','probe.rs','run.py']:shutil.copy2(root/'import'/name,dest/name)
subprocess.run(['python3',str(dest/'run.py')],check=True)
def clean(x):
 if isinstance(x,dict):return {k:clean(v) for k,v in x.items() if k not in ['seconds','stdout','stderr']}
 if isinstance(x,list):return [clean(v) for v in x]
 return x
a=json.loads((root/'import/results.json').read_text());b=json.loads((dest/'results.json').read_text())
assert clean(a['rows'])==clean(b['rows']),'post-rebase input/result difference against0038'
assert len(a['rows'])==72 and all(r['status']=='pass' for r in a['rows'])
print('EXACT BASELINE0038 COMPARISON PASSED 72/72',flush=True)
