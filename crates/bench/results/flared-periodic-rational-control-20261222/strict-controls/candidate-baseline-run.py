import fcntl,hashlib,json,os,shutil,subprocess,traceback,time,signal,datetime
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
head='a2425f344b19db1565b0cbbdfc28da9fe64e0ec1'
fixture='crates/bench/examples/flared_periodic_rational_multiple_sheet_guides.rs'
prefix='/tmp/forge-flared-periodic-rational-multiple-guides-control-candidate'
out=Path(prefix+'-baseline');out.mkdir(exist_ok=False)
status=out/'status.json'
floor=15*1024**3
env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4')
sha=lambda p:hashlib.sha256(Path(p).read_bytes()).hexdigest()
pre=json.loads(Path(prefix+'-preflight.json').read_text())
def record(state,**kw):
 status.write_text(json.dumps(dict(state=state,head=head,publication_allowed=False,disk_floor_bytes=floor,free_bytes=shutil.disk_usage(root).free,**kw),indent=2)+'\n')
def guard(initial=False):
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==head
 assert subprocess.check_output(['git','diff','HEAD','--'],cwd=root)==b''
 assert subprocess.check_output(['git','ls-files','--others','--exclude-standard'],cwd=root,text=True).strip()==fixture
 for p,h in pre['sha256'].items(): assert sha(p)==h,p
 assert shutil.disk_usage(root).free>floor+(1024**3 if initial else 512*1024**2),'disk resource pause'
def run(cmd,timeout):
 proc=subprocess.Popen(cmd,cwd=root,env=env,start_new_session=True)
 start=time.monotonic()
 try:
  while proc.poll() is None:
   if shutil.disk_usage(root).free<=floor+512*1024**2 or time.monotonic()-start>timeout:
    raise RuntimeError('resource guard paused execution; incomplete evidence, disk floor 15 GiB')
   time.sleep(2)
  assert proc.returncode==0,(cmd,proc.returncode)
 except BaseException:
  if proc.poll() is None:
   os.killpg(proc.pid,signal.SIGTERM)
   try: proc.wait(timeout=30)
   except subprocess.TimeoutExpired: os.killpg(proc.pid,signal.SIGKILL);proc.wait()
  raise
try:
 with open(prefix+'-baseline.lock','a') as own:
  fcntl.flock(own,fcntl.LOCK_EX|fcntl.LOCK_NB)
  record('waiting_shared_cargo')
  with open('/tmp/openkernel-cargo-amy.lock','a') as shared:
   fcntl.flock(shared,fcntl.LOCK_EX)
   guard(initial=True);record('compiling_frozen_baseline')
   run(['cargo','build','-p','openkernel-bench','--example','flared_periodic_rational_multiple_sheet_guides','--release','--locked','--offline'],1800)
   guard();record('running_native_frozen_baseline')
   run([str(root/'target/release/examples/flared_periodic_rational_multiple_sheet_guides'),str(out),'--record-baseline'],600)
   guard();rows=json.loads((out/'cases.json').read_text())
   assert len(rows)==24 and all(not r['accepted'] and 'require translated sections' in r['error'] for r in rows)
   record('native_complete_verifying_original_occt_environment',cases=24,accepted=0)
   check="import OCP,scipy,hashlib,json;h=hashlib.sha256(open(OCP.__file__,'rb').read()).hexdigest();assert OCP.__version__=='7.7.2.0' and scipy.__version__=='1.13.1' and h=='bbc01d81857cdf222f509a0244a057405f312c1a7dea0cb8d2aeafb307142355';print(json.dumps(dict(ocp=OCP.__version__,scipy=scipy.__version__,ocp_binary_sha256=h)))"
   original_env=subprocess.check_output(['/usr/bin/python3','-c',check],text=True)
   (out/'original-occt-environment.json').write_text(original_env)
   record('running_original_occt_control_referee',cases=24,accepted=0)
   run(['/usr/bin/python3',prefix+'-referee.py'],600)
   guard();report=json.loads((out/'independent-controls.json').read_text())
   assert report['state']=='all_24_controls_both_schemas_passed' and len(report['results'])==48 and all(r['accepted'] for r in report['results'])
   record('frozen_baseline_and_original_occt_controls_complete',cases=24,accepted=0,controls=24,occt_control_records=48,native_step_xt_readbacks=True,production_changed=False)
except BaseException as e:
 record('blocked',error=repr(e));traceback.print_exc();raise
