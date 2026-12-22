import fcntl,hashlib,json,os,shutil,subprocess,traceback,time,signal,datetime
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
head='56bd3be0ca5864c9397e9482ba5a8eccf67b73be'
fixture='crates/bench/examples/flared_periodic_multiple_sheet_guides.rs'
prefix='/tmp/forge-flared-periodic-multiple-guides'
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
def cleanup_prior_completed_targets():
 stage=Path('/Users/amyzhou/.openkernel-evidence/periodic-rational-multiple-guides-final-20261221')
 receipt=root/'crates/bench/results/periodic-rational-multiple-sheet-guides-20261219/combined-validation'
 manifest=json.loads((receipt/'evidence-sha256.json').read_text())
 publication=json.loads(Path('/Users/amyzhou/.openkernel-evidence/periodic-rational-multiple-guides-publication-20261221.json').read_text())
 assert publication['pushed'] and publication['verified_remote']==head and publication['clean']
 verified=[]
 for rel,h in manifest.items():
  if rel.startswith(('built-native/','built-wheel/','installed-extension/')):
   assert sha(stage/rel)==h,rel
   if rel.startswith('built-native/'):
    live=root/rel[len('built-native/'):]
    if live.exists(): assert sha(live)==h,str(live)
   verified.append(rel)
 assert len([r for r in verified if r.startswith('built-native/')])==25
 report=dict(verified_publication=head,verified_archived_files=verified,removed=[],free_before=shutil.disk_usage(root).free)
 for rel in ['target','python/target','.referee/takeover/mesh-probe/target']:
  p=root/rel
  assert not p.is_symlink() and str(p.resolve()).startswith(str(root)+'/')
  if not p.exists(): continue
  opened=subprocess.run(['/usr/sbin/lsof','-nP','+D',str(p)],capture_output=True,text=True)
  assert opened.returncode==1 and not opened.stdout.strip() and not opened.stderr.strip(),(str(p),opened.stdout,opened.stderr)
  size=sum(f.stat().st_size for f in p.rglob('*') if f.is_file() and not f.is_symlink())
  shutil.rmtree(p)
  report['removed'].append(dict(path=str(p),bytes=size))
 report.update(free_after=shutil.disk_usage(root).free,completed_at=datetime.datetime.now().astimezone().isoformat())
 (out/'prior-completed-target-cleanup.json').write_text(json.dumps(report,indent=2)+'\n')
 print(json.dumps(report),flush=True)
try:
 with open(prefix+'-baseline.lock','a') as own:
  fcntl.flock(own,fcntl.LOCK_EX|fcntl.LOCK_NB)
  record('waiting_shared_cargo')
  with open('/tmp/openkernel-cargo-amy.lock','a') as shared:
   fcntl.flock(shared,fcntl.LOCK_EX)
   guard(initial=True);record('verifying_preserved_published_evidence_before_own_cleanup')
   cleanup_prior_completed_targets()
   guard(initial=True);record('compiling_frozen_baseline')
   run(['cargo','build','-p','openkernel-bench','--example','flared_periodic_multiple_sheet_guides','--release','--locked','--offline'],1800)
   guard();record('running_native_frozen_baseline')
   run([str(root/'target/release/examples/flared_periodic_multiple_sheet_guides'),str(out),'--record-baseline'],600)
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
