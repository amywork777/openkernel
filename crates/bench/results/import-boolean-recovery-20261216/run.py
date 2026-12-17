import hashlib,json,pathlib,subprocess,time,shutil
root=pathlib.Path(__file__).resolve().parent
cache=pathlib.Path('/Users/amyzhou/.codex/worktrees/a7ce/openkernel/.referee/import-corpus')
plan=json.loads((root/'plan.json').read_text()); exe=root/'frozen-01'
receipt={'plan_sha256':hashlib.sha256((root/'plan.json').read_bytes()).hexdigest(),'executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'base_commit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'rows':[]}
receipt['source_patch_sha256']=hashlib.sha256((root/'source.patch').read_bytes()).hexdigest()
for model in plan['files']:
 p=cache/model['file']; assert hashlib.sha256(p.read_bytes()).hexdigest()==model['sha256'],model['id']
 blocked=None
 for tool in plan['tools']:
  for op in plan['operations']:
   if shutil.disk_usage(root).free<10*1024**3:raise SystemExit('disk floor')
   row={'id':model['id'],'tool':tool,'operation':op,'input_sha256':model['sha256']}
   if blocked: row.update(status='input_blocked',reason=blocked)
   else:
    start=time.monotonic()
    try:
     r=subprocess.run([str(exe),str(p),tool,op],capture_output=True,text=True,timeout=plan['deadline_seconds_per_operation'])
     row.update(returncode=r.returncode,stdout=r.stdout,stderr=r.stderr,status='error')
    except subprocess.TimeoutExpired as e:
     row.update(stdout=(e.stdout or b'').decode(),stderr=(e.stderr or b'').decode(),status='timeout')
    row['seconds']=time.monotonic()-start
    for line in row['stdout'].splitlines():
     try: obj=json.loads(line)
     except ValueError:continue
     row[obj['phase']]=obj
    if 'result' in row: row['status']='pass' if row['result']['faults']==0 and row['result']['bounds_ok'] else 'invalid'
    elif 'input' not in row:blocked=row['status']+': '+row['stderr'][:500]
   receipt['rows'].append(row)
   (root/'results.json').write_text(json.dumps(receipt,indent=2)+'\n')
   print(len(receipt['rows']),model['id'],tool,op,row['status'],flush=True)
