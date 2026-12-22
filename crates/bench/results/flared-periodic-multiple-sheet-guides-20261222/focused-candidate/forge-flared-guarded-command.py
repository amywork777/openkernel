import subprocess,fcntl,os,signal,shutil,time,json,sys
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
label=sys.argv[1];expected=int(sys.argv[2]);cmd=sys.argv[3:]
out=Path('/tmp/forge-flared-focused');out.mkdir(exist_ok=True)
status=out/(label+'-status.json')
def record(state,**kw):status.write_text(json.dumps(dict(state=state,command=cmd,expected_exit=expected,**kw),indent=2)+'\n')
record('waiting_shared_cargo')
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX)
 assert shutil.disk_usage(root).free>16*1024**3,'resource pause before build'
 env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
 record('running')
 with open(out/(label+'.log'),'w') as log:
  p=subprocess.Popen(cmd,cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
  start=time.monotonic()
  try:
   while p.poll() is None:
    if shutil.disk_usage(root).free<=15*1024**3+512*1024**2 or time.monotonic()-start>1800:raise RuntimeError('resource guard paused or timed out')
    time.sleep(2)
  except BaseException as e:
   os.killpg(p.pid,signal.SIGTERM);p.wait();record('blocked',error=repr(e));raise
 record('complete' if p.returncode==expected else 'blocked',exit_code=p.returncode,free_bytes=shutil.disk_usage(root).free)
 print(status.read_text());print((out/(label+'.log')).read_text())
 assert p.returncode==expected
