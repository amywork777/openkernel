from pathlib import Path
import subprocess,os,time,json,signal,shutil
root=Path('/tmp/openkernel-fillet-section-charts');out=root/'.referee/section-charts-validation'
meta=json.loads((out/'integration.json').read_text())
assert not (out/'remaining-validation.json').exists(),'Preserve earlier attempts before a deliberate correction'
receipt=dict(status='running',source=meta['candidate'],base=meta['base'],completed=[],minimum_free_GiB=shutil.disk_usage(root).free/1024**3,note='Single canonical full rerun; no publication is performed and no hold is removed. Fresh confirmation waits for both prior and all supplemental controls.')
active={}
def save():(out/'remaining-validation.json').write_text(json.dumps(receipt,indent=2)+'\n')
def start(name):
 assert shutil.disk_usage(root).free>20.5*1024**3,'Disk launch floor'
 log=(out/(name+'-orchestration.log')).open('w',buffering=1)
 p=subprocess.Popen(['python3','-B','-u','/tmp/forge-section-charts-'+name+'.py'],cwd=root,stdout=log,stderr=subprocess.STDOUT,start_new_session=True,env=dict(os.environ,PYTHONDONTWRITEBYTECODE='1'))
 active[name]=(p,log);print('START',name,'PID',p.pid,flush=True);save()
def wait_for(names):
 pending=set(names)
 while pending:
  free=shutil.disk_usage(root).free/1024**3;receipt['minimum_free_GiB']=min(receipt['minimum_free_GiB'],free)
  if 'fresh' not in pending and subprocess.check_output(['git','rev-parse','origin/main'],cwd=root,text=True).strip()!=meta['base']:raise RuntimeError('Published main advanced before fresh opening; preserve evidence and rebase/full rerun')
  if free<=20.25:raise RuntimeError('Disk floor guard: stop owned validation groups before crossing strict20GiB')
  for name in list(pending):
   p,log=active[name];code=p.poll()
   if code is None:continue
   log.close();del active[name];pending.remove(name)
   if code:raise RuntimeError(name+' failed with status '+str(code)+'; inspect retained orchestration/per-job logs, no retries')
   receipt['completed'].append(name);save();print('PASS',name,flush=True)
  if pending:time.sleep(1)
def run(name):start(name);wait_for([name])
try:
 save();run('gates');run('freeze')
 start('surfacing');start('prior');wait_for(['surfacing','prior'])
 run('fresh')
 receipt['status']='pass';save();print('ALL POST-SEARCH VALIDATION COMPLETE; PUBLICATION REMAINS GUARDED',flush=True)
except Exception as e:
 receipt['status']='blocked';receipt['error']=repr(e)
 # Stop parents first, recursively freeze descendants, then terminate leaves
 # before wrappers. Nested command sessions cannot outlive the shared lock.
 selected=set();seen={}
 def process_rows():
  rows={}
  for line in subprocess.check_output(['ps','-axo','pid=,ppid=,command='],text=True).splitlines():
   pid,parent,command=line.strip().split(None,2);rows[int(pid)]=(int(parent),command)
  return rows
 for name,(p,log) in active.items():
  if p.poll() is None:
   try:os.kill(p.pid,signal.SIGSTOP);selected.add(p.pid)
   except ProcessLookupError:pass
 roots=set(selected)
 while True:
  rows=process_rows();seen.update(rows);more={pid for pid,(parent,_) in rows.items() if parent in selected}-selected
  if not more:break
  for pid in more:
   try:os.kill(pid,signal.SIGSTOP)
   except ProcessLookupError:pass
  selected|=more
 receipt['stopped_owned_processes']=[dict(pid=p,parent=seen[p][0],command=seen[p][1]) for p in sorted(selected) if p in seen];save()
 for pid in sorted(selected-roots,reverse=True)+sorted(roots):
  try:os.kill(pid,signal.SIGKILL)
  except ProcessLookupError:pass
 for p,log in active.values():p.wait();log.close()
 save();raise
