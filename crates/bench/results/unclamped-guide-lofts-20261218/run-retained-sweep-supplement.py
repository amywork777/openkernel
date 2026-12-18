from pathlib import Path
import os,subprocess,signal,time,json,shutil
root=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');os.chdir(root)
m=json.loads(Path('/tmp/forge-unclamped-manifest.json').read_text());assert len(m['batches'])==21 and m['batches'][-1]=='exchange_sweeps'
assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==m['source'];assert not subprocess.check_output(['git','status','--porcelain'])
progress=Path('/tmp/forge-unclamped-batches.log');assert progress.read_text().strip().endswith('ALL_BATCHES_PASS')
previous=json.loads(Path('/tmp/forge-unclamped-disk.json').read_text());minimum=shutil.disk_usage(root).free;assert minimum>20*1024**3
with progress.open('a') as f:f.write('ADDING_RETAINED_SWEEP_SUPPLEMENT_ON_SAME_SOURCE '+m['source']+'\nSTART exchange_sweeps\n')
with open('/tmp/forge-unclamped-exchange_sweeps-gates.log','w') as log:
 p=subprocess.Popen(['bash','/tmp/forge-unclamped-exchange_sweeps-gates.sh'],stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
 while p.poll() is None:
  minimum=min(minimum,shutil.disk_usage(root).free)
  if minimum<=20.25*1024**3:os.killpg(p.pid,signal.SIGTERM);p.wait();raise SystemExit('DISK FLOOR')
  time.sleep(1)
 assert p.returncode==0,p.returncode
assert 'UNCLAMPED_EXCHANGE_SWEEPS_PASS' in Path('/tmp/forge-unclamped-exchange_sweeps-gates.log').read_text()
previous['first_20_minimum_free_bytes']=previous['minimum_free_bytes'];previous['supplement_minimum_free_bytes']=minimum;previous['minimum_free_bytes']=min(previous['minimum_free_bytes'],minimum)
Path('/tmp/forge-unclamped-disk.json').write_text(json.dumps(previous,indent=2)+'\n')
with progress.open('a') as f:f.write('PASS exchange_sweeps\nALL_BATCHES_PASS\n')
print('RETAINED_SWEEP_SUPPLEMENT_PASS',m['source'],minimum)
