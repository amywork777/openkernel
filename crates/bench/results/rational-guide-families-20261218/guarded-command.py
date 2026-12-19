import subprocess,sys,os,shutil,signal,time,json,hashlib
from pathlib import Path
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');os.chdir(root)
log=Path(sys.argv[1]);commands=sys.argv[2:]
head=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()
tracked=subprocess.check_output(['git','diff','--binary'])
paths=[p for p in subprocess.check_output(['git','ls-files','--others','--exclude-standard'],text=True).splitlines() if Path(p).suffix in ['.rs','.py'] or Path(p).name in ['Cargo.toml','Cargo.lock','frozen.json']]
new={p:hashlib.sha256(Path(p).read_bytes()).hexdigest() for p in paths}
guard=Path('/tmp/sheets-command-source-guard.py')
guard.write_text('import subprocess,hashlib\nfrom pathlib import Path\nassert subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()=='+repr(head)+'\nassert hashlib.sha256(subprocess.check_output(["git","diff","--binary"])).hexdigest()=='+repr(hashlib.sha256(tracked).hexdigest())+'\nfor p,h in '+repr(new)+'.items(): assert hashlib.sha256(Path(p).read_bytes()).hexdigest()==h,p\n')
args=[]
for c in commands:args+=['python3 '+str(guard),c,'python3 '+str(guard)]
env=dict(os.environ,CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4',PYO3_PYTHON='/tmp/openkernel-sheets-venv/bin/python')
minimum=shutil.disk_usage(root).free
assert minimum>20*1024**3
with log.open('w') as f:
 p=subprocess.Popen(['python3','crates/bench/results/practical-surfacing-20261216/gates.py',*args],stdout=f,stderr=subprocess.STDOUT,env=env,start_new_session=True)
 killed=False
 while p.poll() is None:
  minimum=min(minimum,shutil.disk_usage(root).free)
  if minimum<=20.25*1024**3:os.killpg(p.pid,signal.SIGTERM);p.wait();killed=True;break
  time.sleep(1)
result=dict(rust_test_threads=4,cargo_build_jobs=4,shared_cargo_lock="/tmp/openkernel-cargo-amy.lock",head=head,tracked_diff_sha256=hashlib.sha256(tracked).hexdigest(),untracked_sha256=new,commands=commands,exit_code=p.returncode,minimum_free_bytes=minimum,disk_terminated=killed)
log.with_suffix('.json').write_text(json.dumps(result,indent=2)+'\n')
print(json.dumps(result,indent=2));sys.exit(p.returncode)
