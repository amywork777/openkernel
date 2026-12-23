"""Durable serialized runner: argv = label, then a JSON list of [command, allowed_exits, timeout].
Double-forked, setsid, file stdio only. One shared Cargo lock, four jobs, disk floor.
Every log is kept and an existing label is never overwritten."""
import datetime,fcntl,hashlib,json,os,shutil,signal,subprocess,sys,time,traceback
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');base=Path('/tmp/forge-minimal-section-denominators')
label=sys.argv[1];jobs=json.loads(sys.argv[2]);GIB=1024**3
base.mkdir(exist_ok=True);out=base/label;out.mkdir(exist_ok=False)
if os.fork():os._exit(0)
os.setsid();signal.signal(signal.SIGHUP,signal.SIG_IGN)
if os.fork():os._exit(0)
os.dup2(os.open(os.devnull,os.O_RDONLY),0)
log=os.open(out/'runner.log',os.O_CREAT|os.O_WRONLY|os.O_APPEND,0o644);os.dup2(log,1);os.dup2(log,2)
now=lambda:datetime.datetime.now().astimezone().isoformat()
free=lambda:shutil.disk_usage(root).free
git=lambda *a:subprocess.check_output(['git',*a],cwd=root,text=True)
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
record=dict(label=label,pid=os.getpid(),runner_sha256=sha(__file__),started=now(),minimum_free_bytes=free(),
 env='CARGO_BUILD_JOBS=4 CARGO_INCREMENTAL=0 RUST_TEST_THREADS=4',results=[])
def save(state,**kw):
 record.update(state=state,updated=now(),free_bytes=free(),**kw)
 t=out/'status.tmp';t.write_text(json.dumps(record,indent=2)+'\n');t.replace(out/'status.json')
def stop(p):
 os.killpg(p.pid,signal.SIGTERM)
 try:p.wait(10)
 except subprocess.TimeoutExpired:os.killpg(p.pid,signal.SIGKILL);p.wait()
try:
 while os.getppid()!=1:time.sleep(.05)
 save('waiting_shared_cargo',ppid=os.getppid())
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
  fcntl.flock(lock,fcntl.LOCK_EX)
  dirty=git('status','--porcelain','--untracked-files=all').splitlines()
  save('running',head=git('rev-parse','HEAD').strip(),tree_status=dirty,tree_sha256={l[3:]:sha(root/l[3:]) for l in dirty if (root/l[3:]).is_file()})
  env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
  for index,(cmd,allowed,timeout) in enumerate(jobs):
   assert free()>=16*GIB,'disk preflight below 16 GiB'
   entry=dict(command=cmd,allowed_exits=allowed,log=f'{index}.log',started=now());record['results'].append(entry);save('running')
   with open(out/entry['log'],'w') as f:p=subprocess.Popen(cmd,cwd=root,env=env,stdin=subprocess.DEVNULL,stdout=f,stderr=subprocess.STDOUT,start_new_session=True)
   start=time.monotonic()
   while p.poll() is None:
    left=free();record['minimum_free_bytes']=min(record['minimum_free_bytes'],left)
    if left<=15.5*GIB or time.monotonic()-start>timeout:
     stop(p);raise RuntimeError('resource guard: disk floor or timeout')
    time.sleep(.5)
   entry.update(exit_code=p.returncode,seconds=round(time.monotonic()-start,1),log_sha256=sha(out/entry['log']));save('running')
   if p.returncode not in allowed:raise RuntimeError(f'command {index} exit {p.returncode}, allowed {allowed}')
 save('complete')
except BaseException as e:
 save('blocked',error=repr(e));traceback.print_exc()
