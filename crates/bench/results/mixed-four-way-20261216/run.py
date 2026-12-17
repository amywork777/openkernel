from pathlib import Path
import subprocess,json,hashlib,time
root=Path('.referee/intersection-recovery/mixed-reference/final38');d=root/'wide';d.mkdir(exist_ok=True);exe=root/'frozen-01'
plan={'purpose':'Offline development controls; all mixed sphere fans n4-6 and three expressions at three scale/poses; not a parity holdout','deadline_seconds':20,'cases':[dict(n=n,mode=m,scale=s,pose=p,radius=0.2) for n in [4,5,6] for m in range(3) for s,p in [(0.1,0),(1.,1),(10.,1)]]};(d/'plan.json').write_text(json.dumps(plan,indent=2)+'\n');r={'executable_sha256':hashlib.sha256(exe.read_bytes()).hexdigest(),'plan_sha256':hashlib.sha256((d/'plan.json').read_bytes()).hexdigest(),'denominator':27,'rows':[]}
for case in plan['cases']:
 row=dict(case);start=time.monotonic()
 try:
  p=subprocess.run([str(exe),'sphere',str(case['mode']),str(case['n']),str(case['scale']),str(case['pose']),str(case['radius'])],capture_output=True,text=True,timeout=plan['deadline_seconds'])
  row.update(status='pass' if p.returncode==0 and 'STEP faults []' in p.stdout and 'G1 max_gap' in p.stdout else 'error',returncode=p.returncode,stdout=p.stdout,stderr=p.stderr)
 except subprocess.TimeoutExpired as e:row.update(status='timeout',stdout=(e.stdout or b'').decode(),stderr=(e.stderr or b'').decode())
 row['seconds']=time.monotonic()-start;r['rows'].append(row);(d/'results.json').write_text(json.dumps(r,indent=2)+'\n');print(len(r['rows']),case,row['status'],flush=True)
