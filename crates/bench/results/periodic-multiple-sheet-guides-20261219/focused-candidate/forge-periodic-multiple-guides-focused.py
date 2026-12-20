import os,fcntl,subprocess,shutil,json,time,signal,traceback
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');out=Path('/tmp/forge-periodic-multiple-guides-candidate');out.mkdir(exist_ok=False)
status=out/'focused-status.json';env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
completed=[]
def record(state,**kw):status.write_text(json.dumps(dict(state=state,completed=completed,publication_allowed=False,**kw),indent=2)+'\n')
def run(cmd):
 assert shutil.disk_usage(root).free>20*1024**3
 record('running',command=cmd)
 p=subprocess.Popen(cmd,cwd=root,env=env,start_new_session=True)
 started=time.monotonic()
 while p.poll() is None:
  if shutil.disk_usage(root).free<=20*1024**3 or time.monotonic()-started>1800:
   os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError('Resource guard terminated own command')
  time.sleep(2)
 assert p.returncode==0,(cmd,p.returncode)
 completed.append(cmd);record('between_commands')
try:
 record('waiting_shared_cargo')
 with open('/tmp/openkernel-cargo-amy.lock','a') as f:
  fcntl.flock(f,fcntl.LOCK_EX)
  run(['rustfmt','--edition','2021','crates/model/src/sheet/lofting.rs','crates/model/tests/sheet_periodic_multiple_guides.rs'])
  run(['cargo','test','-p','openkernel-model','--release','--locked','--offline','--test','sheet_periodic_multiple_guides','--test','sheet_guided_rational_lofts','--test','sheet_rational_multiple_guides','--test','sheet_rational_guide_translations','--test','sheet_rational_guide_shapes','--test','sheet_rational_guide_families'])
  run(['cargo','run','-p','openkernel-bench','--example','periodic_multiple_sheet_guides','--release','--locked','--offline','--',str(out)])
 record('native_passed_independent_pending')
except BaseException as e:record('blocked',error=repr(e));traceback.print_exc();raise
