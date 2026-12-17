import fcntl,hashlib,json,os,shutil,signal,subprocess,time
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
out=Path('/tmp/forge-rational-boundaries-local-gates.json')
source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
patch=subprocess.check_output(['git','diff','--binary','HEAD'],cwd=root)
helper=root/'crates/model/src/sheet/patches/coons.rs'
helper_hash=hashlib.sha256(helper.read_bytes()).hexdigest()
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==source
 assert subprocess.check_output(['git','diff','--binary','HEAD'],cwd=root)==patch
 assert hashlib.sha256(helper.read_bytes()).hexdigest()==helper_hash
minimum=shutil.disk_usage(root).free
record=dict(source=source,patch_sha256=hashlib.sha256(patch).hexdigest(),helper_sha256=helper_hash,status='running',steps=[])
env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
commands=[
 ['cargo','fmt','--all','--check'],
 ['cargo','clippy','-p','openkernel-model','--locked','--all-targets','--all-features','--','-D','warnings'],
 ['cargo','test','-p','openkernel-model','--release','--locked','--test','sheet_rational_boundaries','--test','sheet_compatible_ruled','--test','sheet_periodic_blends','--test','sheet_practical_contacts'],
 ['cargo','run','-p','openkernel-bench','--release','--locked','--example','rational_boundary_sheets','--','.referee/rational-boundary-sheets'],
]
try:
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
  print('Waiting for shared Cargo lock',flush=True);fcntl.flock(lock,fcntl.LOCK_EX);print('Acquired shared Cargo lock',flush=True)
  for command in commands:
   guard();free=shutil.disk_usage(root).free;minimum=min(minimum,free)
   assert free>20.5*1024**3,free
   print('RUN',command,flush=True)
   p=subprocess.Popen(command,cwd=root,env=env,start_new_session=True)
   while p.poll() is None:
    free=shutil.disk_usage(root).free;minimum=min(minimum,free)
    if free<=20.25*1024**3:
     os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError('Stopped own process before strict20GiB floor')
    time.sleep(1)
   if p.returncode:raise subprocess.CalledProcessError(p.returncode,command)
   guard();record['steps'].append(dict(command=command,status='pass'));print('PASS',command,flush=True)
  record['status']='pass';print('LOCAL_GATES_PASS',flush=True)
except Exception as error:
 record['status']='failed';record['error']=repr(error);raise
finally:
 record['minimum_free_bytes']=minimum;out.write_text(json.dumps(record,indent=2)+'\n')
