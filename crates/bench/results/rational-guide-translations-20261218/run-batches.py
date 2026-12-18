import json,os,signal,subprocess,time,shutil
from pathlib import Path
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');os.chdir(r)
manifest=json.loads(Path('/tmp/forge-rational-guide-translations-manifest.json').read_text())
minimum=shutil.disk_usage(r).free
assert minimum>20*1024**3
for part in manifest['batches']:
 print('START',part,flush=True)
 with open('/tmp/forge-rational-guide-translations-'+part+'-gates.log','w') as log:
  p=subprocess.Popen(['bash','/tmp/forge-rational-guide-translations-'+part+'-gates.sh'],stdout=log,stderr=subprocess.STDOUT,start_new_session=True)
  while p.poll() is None:
   free=shutil.disk_usage(r).free;minimum=min(minimum,free)
   if free<=20.25*1024**3:
    os.killpg(p.pid,signal.SIGTERM);p.wait();raise SystemExit('BLOCKED: strict disk floor')
   time.sleep(1)
  if p.returncode:raise SystemExit(f'FAILED {part}: {p.returncode}')
 print('PASS',part,flush=True)
Path('/tmp/forge-rational-guide-translations-disk.json').write_text(json.dumps(dict(minimum_free_bytes=minimum,strict_floor_bytes=20*1024**3)))
print('ALL_BATCHES_PASS',flush=True)
