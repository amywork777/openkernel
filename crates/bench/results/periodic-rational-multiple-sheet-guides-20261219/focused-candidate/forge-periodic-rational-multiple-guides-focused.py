import os,fcntl,subprocess,shutil,json,time,signal,traceback,hashlib
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');out=Path('/tmp/forge-periodic-rational-multiple-guides-candidate');out.mkdir(exist_ok=False)
status=out/'focused-status.json';env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
paths=[root/'crates/model/src/sheet/lofting.rs',root/'crates/model/tests/sheet_periodic_rational_multiple_guides.rs',root/'crates/bench/examples/periodic_rational_multiple_sheet_guides.rs',Path('/tmp/forge-periodic-rational-multiple-guides-candidate-referee.py')]
frozen={str(p):sha(p) for p in paths};head=subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()
completed=[]
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==head
 assert all(sha(p)==h for p,h in frozen.items())
 assert shutil.disk_usage(root).free>20*1024**3+512*1024**2
def record(state,**kw):status.write_text(json.dumps(dict(state=state,source=head,sha256=frozen,completed=completed,publication_allowed=False,**kw),indent=2)+'\n')
def run(cmd):
 guard();record('running',command=cmd)
 p=subprocess.Popen(cmd,cwd=root,env=env,start_new_session=True);started=time.monotonic()
 while p.poll() is None:
  if shutil.disk_usage(root).free<=20*1024**3+512*1024**2 or time.monotonic()-started>1800:
   os.killpg(p.pid,signal.SIGTERM);p.wait(timeout=30);raise RuntimeError('Resource guard terminated own command')
  time.sleep(2)
 assert p.returncode==0,(cmd,p.returncode)
 guard();completed.append(cmd);record('between_commands')
try:
 record('waiting_shared_cargo')
 with open('/tmp/forge-periodic-rational-multiple-guides-focused.lock','a') as owned:
  fcntl.flock(owned,fcntl.LOCK_EX|fcntl.LOCK_NB)
  with open('/tmp/openkernel-cargo-amy.lock','a') as shared:
   fcntl.flock(shared,fcntl.LOCK_EX);assert shutil.disk_usage(root).free>21*1024**3
   baseline=root/'crates/bench/results/periodic-rational-multiple-sheet-guides-20261219/baseline'
   original=json.loads((baseline/'evidence-sha256.json').read_text())
   assert all(sha(baseline/p)==h for p,h in original.items())
   cmd=['cargo','test','-p','openkernel-model','--release','--locked','--offline']
   for test in ['sheet_periodic_rational_multiple_guides','sheet_periodic_multiple_guides','sheet_guided_rational_lofts','sheet_rational_multiple_guides','sheet_rational_guide_translations','sheet_rational_guide_shapes','sheet_rational_guide_families']:cmd.extend(['--test',test])
   run(cmd)
   run(['cargo','run','-p','openkernel-bench','--example','periodic_rational_multiple_sheet_guides','--release','--locked','--offline','--',str(out)])
  verify="import OCP,scipy,hashlib;from pathlib import Path;assert OCP.__version__=='7.7.2.0' and scipy.__version__=='1.13.1';assert hashlib.sha256(Path(OCP.__file__).read_bytes()).hexdigest()=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355';print('EXACT ORIGINAL OCCT INTERPRETER VERIFIED')"
  run(['/usr/bin/python3','-c',verify])
  for kind in ['controls','target']:run(['/usr/bin/python3','/tmp/forge-periodic-rational-multiple-guides-candidate-referee.py','--kind',kind])
  run(['/usr/bin/python3','-c',verify])
  guard();assert all(sha(baseline/p)==h for p,h in original.items())
  record('focused_native_and_independent_passed_manual_review_required',baseline_hashes_reverified=True)
except BaseException as e:record('blocked',error=repr(e));traceback.print_exc();raise
