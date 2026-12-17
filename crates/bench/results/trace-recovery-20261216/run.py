import hashlib,json,pathlib,subprocess,time,shutil
root=pathlib.Path(__file__).resolve().parent
plan=json.loads((root/'plan.json').read_text());exe=root/'frozen-01'
receipt={'plan_sha256':hashlib.sha256((root/'plan.json').read_bytes()).hexdigest(),'executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'base_commit':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'rows':[]}
(root/'source.patch').write_bytes(subprocess.check_output(['git','diff','--','crates/geom','crates/model/tests/general_corners.rs']))
for kind,n in plan['cases']:
 assert shutil.disk_usage(root).free>10*1024**3
 row={'kind':kind,'valence':n};start=time.monotonic()
 try:
  r=subprocess.run([str(exe),kind,str(plan['mode']),str(n)],capture_output=True,text=True,timeout=plan['deadline_seconds'])
  row.update(returncode=r.returncode,stdout=r.stdout,stderr=r.stderr,status='pass' if r.returncode==0 and 'closed true' in r.stdout and 'STEP faults []' in r.stdout and 'blend error' not in r.stdout else 'error')
 except subprocess.TimeoutExpired as e:row.update(status='timeout',stdout=(e.stdout or b'').decode(),stderr=(e.stderr or b'').decode())
 row['elapsed_seconds']=time.monotonic()-start
 receipt['rows'].append(row);(root/'results.json').write_text(json.dumps(receipt,indent=2)+'\n');print(kind,n,row['status'],flush=True)
