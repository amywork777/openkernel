from pathlib import Path
import subprocess,json,hashlib,os,fcntl,shutil,time,signal
root=Path('/tmp/openkernel-fillet-section-charts');out=root/'.referee/section-charts-validation';meta=json.loads((out/'integration.json').read_text());dest=out/'periodic-sweeps-supplement.json'
assert not dest.exists(),'Preserve any previous attempt before correction'
prior=root/'crates/bench/results/compatible-ruled-sheets-20261217/exchange0-gates.sh'
assert 'periodic_sheet_sweeps' in prior.read_text()
commands=[['cargo','run','-p','openkernel-bench','--release','--locked','--offline','--example','periodic_sheet_sweeps','--','.referee/periodic-sheet-sweeps'],['/usr/bin/python3','crates/bench/results/periodic-sheet-sweeps-20261217/referee.py']]
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4',CARGO_NET_OFFLINE='true',PYTHONDONTWRITEBYTECODE='1');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
r=dict(source=meta['candidate'],base=meta['base'],status='running',steps=[],minimum_free_GiB=shutil.disk_usage(root).free/1024**3,reason='Latest rational-boundary gate templates omit the prior periodic-sweep generator/referee. Restore the unchanged prior control before opening projection holdout.',prior_template_sha256=hashlib.sha256(prior.read_bytes()).hexdigest())
def save():dest.write_text(json.dumps(r,indent=2)+'\n')
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['candidate']
 assert not subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
try:
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock,(out/'periodic-sweeps-supplement.log').open('w',buffering=1) as log:
  for args in commands:
   print('WAITING FOR SHARED CARGO LOCK',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
   try:
    guard();assert shutil.disk_usage(root).free>20.5*1024**3,'Disk launch floor';save()
    print('RUN',args,flush=True);p=subprocess.Popen(args,cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
    while p.poll() is None:
     free=shutil.disk_usage(root).free/1024**3;r['minimum_free_GiB']=min(r['minimum_free_GiB'],free)
     if free<=20.25:os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError('Disk floor guard')
     time.sleep(1)
    r['steps'].append(dict(command=args,returncode=p.returncode));save();assert p.returncode==0,args;guard()
   finally:fcntl.flock(lock,fcntl.LOCK_UN)
  r['status']='pass';save();print('RESTORED PERIODIC SWEEP CONTROL PASSED',flush=True)
except Exception as e:r['status']='blocked';r['error']=repr(e);save();raise
