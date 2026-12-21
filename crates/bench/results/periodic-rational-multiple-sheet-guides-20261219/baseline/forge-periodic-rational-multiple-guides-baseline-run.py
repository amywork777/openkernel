import fcntl,hashlib,json,os,shutil,subprocess,traceback
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
fixture='crates/bench/examples/periodic_rational_multiple_sheet_guides.rs'
head='70f255513ad3333d03c608a70fa0d4fd36436c7c'
out=Path('/tmp/forge-periodic-rational-multiple-guides-baseline')
out.mkdir(exist_ok=False)
status=out/'status.json'
env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
def record(state,**kw):
 status.write_text(json.dumps(dict(state=state,head=head,fixture_sha256=hashlib.sha256((root/fixture).read_bytes()).hexdigest(),publication_allowed=False,**kw),indent=2)+'\n')
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==head
 assert subprocess.check_output(['git','diff','HEAD','--'],cwd=root)==b''
 assert subprocess.check_output(['git','ls-files','--others','--exclude-standard'],cwd=root,text=True).strip()==fixture
 assert shutil.disk_usage(root).free>21*1024**3
try:
 with open('/tmp/forge-periodic-rational-multiple-guides-baseline.lock','a') as owned:
  fcntl.flock(owned,fcntl.LOCK_EX|fcntl.LOCK_NB)
  record('waiting_shared_cargo')
  with open('/tmp/openkernel-cargo-amy.lock','a') as shared:
   fcntl.flock(shared,fcntl.LOCK_EX)
   guard()
   subprocess.run(['rustfmt','--edition','2021',fixture],cwd=root,env=env,check=True)
   record('compiling')
   cmd=['cargo','build','-p','openkernel-bench','--example','periodic_rational_multiple_sheet_guides','--release','--locked','--offline']
   import time
   proc=subprocess.Popen(cmd,cwd=root,env=env,start_new_session=True)
   start=time.monotonic()
   while proc.poll() is None:
    if shutil.disk_usage(root).free<=20*1024**3+512*1024**2 or time.monotonic()-start>1800:
     import signal
     os.killpg(proc.pid,signal.SIGTERM)
     proc.wait(timeout=30)
     raise RuntimeError('compile resource guard stopped build; incomplete evidence')
    time.sleep(2)
   assert proc.returncode==0,proc.returncode
   guard();record('running_frozen_baseline')
   subprocess.run([str(root/'target/release/examples/periodic_rational_multiple_sheet_guides'),str(out),'--record-baseline'],cwd=root,env=env,check=True,timeout=600)
   guard()
   rows=json.loads((out/'cases.json').read_text())
   assert len(rows)==24
   assert all(not r['accepted'] for r in rows)
   assert all('open' in r['error'] for r in rows)
   record('native_baseline_complete_independent_occt_pending',cases=24,accepted=0,single_guide_controls=24,native_step_xt_readbacks=True)
except BaseException as e:
 record('blocked',error=repr(e));traceback.print_exc();raise
