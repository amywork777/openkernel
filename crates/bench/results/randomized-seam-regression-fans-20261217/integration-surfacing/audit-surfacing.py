from pathlib import Path
import os,subprocess,fcntl,json,hashlib,shlex,shutil,time,signal
root=Path('/tmp/openkernel-fan-revolution-integration');out=root/'.referee/revolution-integration';meta=json.loads((out/'integration.json').read_text())
py='/tmp/openkernel-sheets-venv/bin/python';site=out/'python-site';wheels=out/'wheels';wheels.mkdir(exist_ok=True)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',CARGO_NET_OFFLINE='true',PYO3_PYTHON=py,PYTHONPATH=str(site));env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
receipt=dict(source=meta['candidate'],tree=subprocess.check_output(['git','rev-parse','HEAD^{tree}'],cwd=root,text=True).strip(),base=meta['base'],status='running',steps=[],minimum_free_GiB=shutil.disk_usage(root).free/1024**3,python_site=str(site),note='New wheel installed to an isolated target directory; existing Sheets environment is read-only. Prior source/measurement budgets unchanged.')
def save(): (out/'surfacing-validation.json').write_text(json.dumps(receipt,indent=2)+'\n')
def sha(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['candidate']
 assert not subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
def run(args,log):
 print('WAITING FOR SHARED CARGO LOCK',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
 guard();free=shutil.disk_usage(root).free;receipt['minimum_free_GiB']=min(receipt['minimum_free_GiB'],free/1024**3)
 if free<=20.5*1024**3:raise RuntimeError('Disk launch floor')
 print('RUN',shlex.join(args),flush=True);print('RUN',shlex.join(args),file=log,flush=True);start=time.monotonic()
 p=subprocess.Popen(args,cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
 while p.poll() is None:
  free=shutil.disk_usage(root).free;receipt['minimum_free_GiB']=min(receipt['minimum_free_GiB'],free/1024**3)
  if free<=20.25*1024**3:
   os.killpg(p.pid,signal.SIGTERM);p.wait();raise RuntimeError('Stopped own command before disk floor')
  time.sleep(1)
 receipt['steps'].append(dict(command=args,returncode=p.returncode,seconds=time.monotonic()-start));save()
 if p.returncode:raise subprocess.CalledProcessError(p.returncode,args)
 guard();print('PASS',shlex.join(args),flush=True);fcntl.flock(lock,fcntl.LOCK_UN)

try:
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock,(out/'surfacing-gates.log').open('w',buffering=1) as log:
  print('WAITING FOR SHARED CARGO LOCK',flush=True);fcntl.flock(lock,fcntl.LOCK_EX)
  canonical=json.loads(Path('/tmp/forge-seam-final-validation-base.json').read_text())
  assert canonical['base']==meta['base']
  assert subprocess.check_output(['git','rev-parse',canonical['candidate']+'^{tree}'],cwd=root,text=True).strip()==receipt['tree']
  assert Path('/tmp/forge-seam-final-source-gates.log').read_text().endswith('FULL SOURCE GATES PASSED\n')
  receipt['canonical_source_gates']=canonical;save()
  prior=json.loads((out/'surfacing-attempt-01/surfacing-validation.json').read_text())
  assert prior['source']==meta['candidate'] and all(s['returncode']==0 for s in prior['steps'][:4])
  assert len(prior['steps'])==5 and prior['steps'][4]['returncode']==1
  wheel=Path(prior['wheel']['path']);assert sha(wheel)==prior['wheel']['sha256']
  receipt['wheel']=prior['wheel'];receipt['previous_successful_steps']=prior['steps'][:4]
  receipt['setup_correction']='Canonicalize both /tmp paths. Original failed guard retained in surfacing-attempt-01; loaded module hash independently matched the wheel. No source/budget/evaluator change.'
  receipt['prior_attempt']='surfacing-attempt-01/surfacing-validation.json';save()
  check="import openkernel,openkernel._native,hashlib,json,pathlib; p=pathlib.Path(openkernel._native.__file__).resolve(); assert p.is_relative_to(pathlib.Path("+repr(str(site))+ " ).resolve()); print(json.dumps(dict(module=str(p),sha256=hashlib.sha256(p.read_bytes()).hexdigest())))"
  run([py,'-c',check],log)
  run([py,'-m','pytest','python/tests','-q'],log)
  # Replay the published revolution milestone's complete prior control commands.
  folder=root/'crates/bench/results/periodic-sheet-revolutions-20261217'
  batches=['exchange_new','exchange0','exchange1a','exchange1b','exchange1c','exchange2','controls0','controls1','controls2']
  commands=[]
  for batch in batches:
   script=folder/(batch+'-gates.sh')
   for line in script.read_text().splitlines():
    if line.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '):
     for command in shlex.split(line)[2:]:
      if command.startswith('test ') or command=='git rev-parse HEAD':continue
      args=shlex.split(command);commands.append(dict(batch=batch,command=args))
  (out/'surfacing-replay-plan.json').write_text(json.dumps(dict(source=meta['candidate'],batches=batches,commands=commands),indent=2)+'\n')
  for item in commands:run(item['command'],log)
  receipt['status']='pass';save();print('FULL SURFACING REPLAY PASSED',flush=True)
except Exception as e:
 receipt['status']='blocked';receipt['error']=repr(e);save();raise
