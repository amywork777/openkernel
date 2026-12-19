from pathlib import Path
import os, subprocess, fcntl, json, hashlib, shlex, shutil, time, signal, zipfile
root=Path('/tmp/openkernel-fillet-section-charts')
out=root/'.referee/section-charts-validation'
meta=json.loads((out/'integration.json').read_text())
py='/tmp/openkernel-sheets-venv/bin/python'
site=out/'python-site'
wheels=out/'wheels'
wheels.mkdir(exist_ok=True)
assert not (out/'surfacing-validation.json').exists(), 'Preserve previous attempts before a deliberate correction'
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',CARGO_NET_OFFLINE='true',RUST_TEST_THREADS='4',PYTHONDONTWRITEBYTECODE='1',PYO3_PYTHON=py,PYTHONPATH=str(site))
env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
receipt=dict(source=meta['candidate'],tree=subprocess.check_output(['git','rev-parse','HEAD^{tree}'],cwd=root,text=True).strip(),base=meta['base'],status='running',steps=[],minimum_free_GiB=shutil.disk_usage(root).free/1024**3,python_site=str(site),note='Fresh wheel installed into an isolated target directory; existing Sheets environment is read-only. Published surfacing cases and measurement budgets unchanged.')
def save(): (out/'surfacing-validation.json').write_text(json.dumps(receipt,indent=2)+'\n')
def sha(p): return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def guard():
 assert subprocess.check_output(['git','rev-parse','HEAD'],cwd=root,text=True).strip()==meta['candidate']
 assert not subprocess.check_output(['git','status','--porcelain'],cwd=root,text=True).strip()
def run(args,log):
 print('WAITING FOR SHARED CARGO LOCK',flush=True)
 fcntl.flock(lock,fcntl.LOCK_EX)
 try:
  guard()
  free=shutil.disk_usage(root).free
  receipt['minimum_free_GiB']=min(receipt['minimum_free_GiB'],free/1024**3)
  if free<=20.5*1024**3: raise RuntimeError('Disk launch floor')
  print('RUN',shlex.join(args),flush=True)
  print('RUN',shlex.join(args),file=log,flush=True)
  start=time.monotonic()
  p=subprocess.Popen(args,cwd=root,env=env,stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
  while p.poll() is None:
   free=shutil.disk_usage(root).free
   receipt['minimum_free_GiB']=min(receipt['minimum_free_GiB'],free/1024**3)
   if free<=20.25*1024**3:
    os.killpg(p.pid,signal.SIGTERM)
    p.wait()
    raise RuntimeError('Stopped own command before strict disk floor')
   time.sleep(1)
  receipt['steps'].append(dict(command=args,returncode=p.returncode,seconds=time.monotonic()-start))
  save()
  if p.returncode: raise subprocess.CalledProcessError(p.returncode,args)
  guard()
  print('PASS',shlex.join(args),flush=True)
 finally:
  fcntl.flock(lock,fcntl.LOCK_UN)
folder=root/'crates/bench/results/rational-network-families-20261218'
batches=[b for b in json.loads((folder/'batch-manifest.json').read_text())['batches'] if not b.startswith('core')]
assert len(batches)==21
commands=[]
for batch in batches:
 script=folder/(batch+'-gates.sh')
 for line in script.read_text().splitlines():
  if line.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '):
   for command in shlex.split(line)[2:]:
    if command.startswith('test ') or command=='git rev-parse HEAD': continue
    commands.append(dict(batch=batch,command=shlex.split(command),published_script_sha256=sha(script)))
(out/'surfacing-replay-plan.json').write_text(json.dumps(dict(source=meta['candidate'],base=meta['base'],batches=batches,commands=commands),indent=2)+'\n')
try:
 with open('/tmp/openkernel-cargo-amy.lock','a') as lock,(out/'surfacing-gates.log').open('w',buffering=1) as log:
  print('WAITING FOR SHARED CARGO LOCK',flush=True)
  fcntl.flock(lock,fcntl.LOCK_EX)
  guard()
  assert (out/'source-gates.log').read_text().endswith('FULL SOURCE GATES PASSED\n')
  receipt['source_gate_log_sha256']=sha(out/'source-gates.log')
  save()
  fcntl.flock(lock,fcntl.LOCK_UN)
  run(['cargo','clippy','--manifest-path','python/Cargo.toml','--all-targets','--locked','--offline','--','-D','warnings'],log)
  run(['cargo','clippy','--manifest-path','python/Cargo.toml','--all-targets','--locked','--offline','--all-features','--','-D','warnings'],log)
  run(['/tmp/openkernel-sheets-venv/bin/maturin','build','--manifest-path','python/Cargo.toml','--release','--locked','--offline','--interpreter',py,'--out',str(wheels)],log)
  wheel_list=list(wheels.glob('*.whl'))
  assert len(wheel_list)==1
  wheel=wheel_list[0]
  receipt['wheel']=dict(path=str(wheel),sha256=sha(wheel))
  save()
  assert not site.exists(), 'Do not overlay an existing wheel installation'
  run([py,'-m','pip','install','--no-index','--no-deps','--target',str(site),str(wheel)],log)
  with zipfile.ZipFile(wheel) as z:
   extensions=[n for n in z.namelist() if n.startswith('openkernel/_native') and n.endswith('.so')]
   assert len(extensions)==1
   extension_sha=hashlib.sha256(z.read(extensions[0])).hexdigest()
  check="import openkernel._native,hashlib,json,pathlib; p=pathlib.Path(openkernel._native.__file__).resolve(); assert p.is_relative_to(pathlib.Path("+repr(str(site))+").resolve()); h=hashlib.sha256(p.read_bytes()).hexdigest(); assert h=="+repr(extension_sha)+"; print(json.dumps(dict(module=str(p),sha256=h)))"
  run([py,'-c',check],log)
  receipt['native_extension_sha256']=extension_sha
  save()
  run([py,'-m','pytest','python/tests','-q'],log)
  for item in commands: run(item['command'],log)
  receipt['status']='pass'
  save()
  print('FULL SURFACING REPLAY PASSED',flush=True)
except Exception as e:
 receipt['status']='blocked'
 receipt['error']=repr(e)
 save()
 raise
