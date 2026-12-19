from pathlib import Path
import os,subprocess,fcntl,json,shutil,time,signal
root=Path('/tmp/openkernel-fillet-section-charts');out=root/'.referee/section-charts-validation';meta=json.loads((out/'integration.json').read_text())
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4',PYTHONDONTWRITEBYTECODE='1');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
minimum=shutil.disk_usage(root).free

def check_source():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['candidate']
 assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],cwd=root,text=True).strip()

def run(args,log):
 global minimum
 check_source();free=shutil.disk_usage(root).free;minimum=min(minimum,free)
 if free<=20.5*1024**3:raise RuntimeError(f'Disk launch floor: {free/1024**3:.3f} GiB')
 print('RUN',args,flush=True);print('RUN',args,file=log,flush=True)
 p=subprocess.Popen(args,cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
 while p.poll() is None:
  free=shutil.disk_usage(root).free;minimum=min(minimum,free)
  if free<=20.25*1024**3:
   os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError(f'Stopped own build before strict 20 GiB floor: {free/1024**3:.3f} GiB')
  time.sleep(1)
 if p.returncode:raise subprocess.CalledProcessError(p.returncode,args)
 check_source();print('PASS',args,flush=True)

receipt=dict(source=meta,steps=[],status='running')
try:
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock, (out/'source-gates.log').open('w',buffering=1) as log:
  partition=json.loads((out/'rust-test-partition.json').read_text());assert partition['source']==meta['candidate']
  for args in partition['commands']:
   print('WAITING FOR SHARED CARGO LOCK',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
   try:run(args,log);receipt['steps'].append(dict(command=args,status='pass'))
   finally:fcntl.flock(lock,fcntl.LOCK_UN)
  log.write('FULL SOURCE GATES PASSED\n');receipt['status']='pass'
except Exception as e:
 receipt['status']='blocked';receipt['error']=repr(e);raise
finally:
 receipt['minimum_free_GiB']=minimum/1024**3;(out/'source-gates.json').write_text(json.dumps(receipt,indent=2)+'\n')
