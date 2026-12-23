"""Durable serialized runner: argv = label, then JSON list of [command, expected_exit, timeout].
Double-forked, setsid, file stdio only. Preserves every log; never overwrites an existing label."""
import datetime,fcntl,hashlib,json,os,shutil,signal,subprocess,sys,time,traceback
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
base=Path('/tmp/forge-varying-rational-sections');progress=Path('/tmp/forge-varying-rational-sections-progress.json')
label=sys.argv[1];jobs=json.loads(sys.argv[2])
base.mkdir(exist_ok=True);out=base/label;out.mkdir(exist_ok=False)
if os.fork():os._exit(0)
os.setsid();signal.signal(signal.SIGHUP,signal.SIG_IGN)
if os.fork():os._exit(0)
null=os.open(os.devnull,os.O_RDONLY);os.dup2(null,0)
log=os.open(out/'runner.log',os.O_CREAT|os.O_WRONLY|os.O_APPEND,0o644);os.dup2(log,1);os.dup2(log,2)
now=lambda:datetime.datetime.now().astimezone().isoformat()
free=lambda:shutil.disk_usage(root).free
git=lambda *a:subprocess.check_output(['git',*a],cwd=root,text=True)
record=dict(label=label,pid=os.getpid(),runner=__file__,runner_sha256=hashlib.sha256(Path(__file__).read_bytes()).hexdigest(),started=now(),log_dir=str(out),state='starting',
 env='PATH=/Users/amyzhou/.cargo/bin:inherited CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 RUST_TEST_THREADS=4',results=[])
def save(state,**kw):
 record.update(state=state,updated=now(),free_bytes=free(),**kw)
 (out/'status.json').write_text(json.dumps(record,indent=2)+'\n')
 with open(str(progress)+'.lock','a') as l:
  fcntl.flock(l,fcntl.LOCK_EX)
  p=json.loads(progress.read_text()) if progress.exists() else {}
  p.setdefault('runs',{})[label]=record;p['current']=dict(label=label,pid=record['pid'],state=state,runner=__file__)
  t=Path(str(progress)+'.tmp');t.write_text(json.dumps(p,indent=2)+'\n');t.replace(progress)
try:
 save('waiting_shared_cargo')
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
  fcntl.flock(lock,fcntl.LOCK_EX)
  assert free()>=16*1024**3,'disk preflight below 16 GiB'
  save('running',head=git('rev-parse','HEAD').strip(),tree_status=git('status','--short'),worktree_diff_sha256=hashlib.sha256(git('diff','HEAD').encode()).hexdigest())
  env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
  for index,(cmd,expected,timeout) in enumerate(jobs):
   entry=dict(command=cmd,expected_exit=expected,log=str(out/f'{index}.log'),started=now());record['results'].append(entry);save('running')
   with open(entry['log'],'w') as f:p=subprocess.Popen(cmd,cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=f,stderr=subprocess.STDOUT,start_new_session=True)
   start=time.monotonic()
   while p.poll() is None:
    if free()<=15*1024**3+512*1024**2 or time.monotonic()-start>timeout:
     os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError('resource guard: disk floor or timeout')
    time.sleep(1)
   entry.update(exit_code=p.returncode,seconds=round(time.monotonic()-start,1),log_sha256=hashlib.sha256(Path(entry['log']).read_bytes()).hexdigest())
   save('running')
   if expected is not None and p.returncode!=expected:raise RuntimeError(f'command {index} exit {p.returncode}, expected {expected}')
 save('complete')
except BaseException as e:
 save('blocked',error=repr(e));traceback.print_exc()
