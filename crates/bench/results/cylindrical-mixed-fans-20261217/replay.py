import os,fcntl
from pathlib import Path
os.chdir('/Users/amyzhou/Desktop/Code/openkernel')
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX)
 assert 'FULL SOURCE GATES PASSED' in Path('/tmp/forge-analytic-gates.log').read_text()
from pathlib import Path
import subprocess,os,fcntl,shutil,json,hashlib,re,time
root=Path('.referee/mixed-frontier/forge-analytic-gated')
assert (root/'frozen-01').exists()
script=Path('crates/bench/results/mixed-four-way-continuation-20261216/run.py').read_text().replace('forge-gated','forge-analytic-gated')
(root/'run.py').write_text(script)
subprocess.run(['python3',str(root/'run.py')],check=True)
occt=root/'check_occt.py';occt.write_text(Path('crates/bench/results/mixed-four-way-continuation-20261216/check_occt.py').read_text().replace('len(rows)==21','len(rows)==27'))
subprocess.run(['python3',str(occt),str(root)],check=True)
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX);assert shutil.disk_usage('.').free>20*1024**3
 env=dict(os.environ,CARGO_TARGET_DIR=str(Path('.referee/target-analytic-aca7-source').resolve()),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
 subprocess.run(['cargo','build','--release','--offline','--manifest-path','/tmp/openkernel-import-booleans/Cargo.toml'],env=env,check=True)
 target=root/'import';target.mkdir(exist_ok=True)
 shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-import-booleans',target/'frozen-01')
 for file in ['plan.json','run.py','probe.rs']:shutil.copy2(Path('.referee/mixed-frontier/forge-gated/import')/file,target/file)
 baseline=root/'import-baselinef171';baseline.mkdir(exist_ok=True)
 baseline_env=dict(env,CARGO_TARGET_DIR=str(Path('.referee/target-analytic-aca7-baseline').resolve()))
 subprocess.run(['cargo','build','--release','--offline','--manifest-path','/tmp/openkernel-import-booleansf171/Cargo.toml'],env=baseline_env,check=True)
 shutil.copy2(Path(baseline_env['CARGO_TARGET_DIR'])/'release/openkernel-import-booleans',baseline/'frozen-01')
 for file in ['plan.json','run.py','probe.rs']:shutil.copy2(target/file,baseline/file)
 primary=root/'primary';primary.mkdir(exist_ok=True)
 source=Path('/tmp/openkernel-mixed-carriers/src/main.rs');full=source.read_bytes()
 try:
  source.write_bytes(Path('/tmp/forge-fan-primary-probe.rs').read_bytes())
  subprocess.run(['cargo','build','--release','--offline','--manifest-path','/tmp/openkernel-mixed-carriers/Cargo.toml'],env=env,check=True)
  shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-mixed-carriers',primary/'frozen-01')
  shutil.copy2(source,primary/'probe.rs')
 finally:source.write_bytes(full)
subprocess.run(['python3',str(target/'run.py')],check=True)
subprocess.run(['python3',str(baseline/'run.py')],check=True)
plan={'scope':'Single primary toroidal rolling strip, not all edges or arbitrary fan support','deadline_seconds':20,'cases':[dict(n=n,mode=0,scale=s,pose=p,radius=0.2) for n in [5,6] for s,p in [(0.1,0),(1.,1),(10.,1)]]}
(primary/'plan.json').write_text(json.dumps(plan,indent=2)+'\n')
out={'plan_sha256':hashlib.sha256((primary/'plan.json').read_bytes()).hexdigest(),'executable_sha256':hashlib.sha256((primary/'frozen-01').read_bytes()).hexdigest(),'rows':[]}
for case in plan['cases']:
 args=[str(primary/'frozen-01'),'sphere',str(case['mode']),str(case['n']),str(case['scale']),str(case['pose']),str(case['radius'])]
 start=time.monotonic();p=subprocess.run(args,capture_output=True,text=True,timeout=20)
 row=dict(case,status='pass' if p.returncode==0 and 'STEP faults []' in p.stdout else 'error',returncode=p.returncode,stdout=p.stdout,stderr=p.stderr,seconds=time.monotonic()-start)
 out['rows'].append(row);(primary/'results.json').write_text(json.dumps(out,indent=2)+'\n')
 assert row['status']=='pass',row
subprocess.run(['python3','/tmp/forge-fan-primary-occt.py',str(primary)],check=True)
def clean(value):
 if isinstance(value,dict):return {k:clean(v) for k,v in value.items() if k not in ['seconds','stdout','stderr']}
 if isinstance(value,list):return [clean(v) for v in value]
 return value
def fields(file):
 return clean(json.loads(file.read_text())['rows'])
a=fields(target/'results.json');b=fields(root/'import-baselinef171/results.json')
assert a==b, 'import result/input fields changed against rebuiltf17101d baseline'
print('FROZEN FULL REPLAY 27/27; OCCT27/27; IMPORT72/72 UNCHANGED; PRIMARY6/6',flush=True)
