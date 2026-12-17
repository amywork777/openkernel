import fcntl,hashlib,json,os,shutil,signal,subprocess,time
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
source='7a7adc42ab1c46a2b5c9bf721130c8f1cd64af79'
artifacts=root/'.referee/rational-boundary-sheets'
def hashes():return {p.name:hashlib.sha256(p.read_bytes()).hexdigest() for p in artifacts.iterdir() if p.suffix in ['.step','.x_t'] or p.name=='cases.json'}
frozen=hashes();assert len(frozen)==49
minimum=shutil.disk_usage(root).free
record=dict(source=source,status='running',artifact_sha256=frozen)
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==source
 assert not subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
 assert frozen==hashes()
try:
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
  print('Waiting for shared Cargo lock',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
  guard();assert shutil.disk_usage(root).free>20.5*1024**3
  command=['/usr/bin/python3','crates/bench/results/rational-boundary-sheets-20261217/referee.py','--output','.referee/rational-boundary-sheets']
  print('RUN',command,flush=True)
  p=subprocess.Popen(command,cwd=root,start_new_session=True)
  while p.poll() is None:
   free=shutil.disk_usage(root).free;minimum=min(minimum,free)
   if free<=20.25*1024**3:
    os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError('Stopped own process before20GiB floor')
   time.sleep(1)
  if p.returncode:raise subprocess.CalledProcessError(p.returncode,command)
  guard();record['status']='pass';print('LOCAL_REFEREE_PASS',flush=True)
except Exception as error:
 record['status']='failed';record['error']=repr(error);raise
finally:
 record['minimum_free_bytes']=minimum
 Path('/tmp/forge-rational-boundaries-local-referee.json').write_text(json.dumps(record,indent=2)+'\n')
