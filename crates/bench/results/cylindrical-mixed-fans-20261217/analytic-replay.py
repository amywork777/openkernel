from pathlib import Path
import subprocess,json,hashlib,time
root=Path('.referee/mixed-frontier/forge-analytic-gated')
new=root/'analytic';new.mkdir(exist_ok=True)
plan={'purpose':'Original cylindrical stopping fans; same primary spherical rails; not arbitrary-support parity','deadline_seconds':20,'cases':[dict(n=n,mode=0,scale=s,pose=p,radius=0.2) for n in [4,5,6] for s,p in [(0.1,0),(1.,1),(10.,1)]]}
(new/'plan.json').write_text(json.dumps(plan,indent=2)+'\n')
for label,exe in [('baseline',Path('.referee/mixed-frontier/forge-analytic-baseline/frozen-01')),('candidate',root/'analytic-frozen-01')]:
 rows=[]
 for case in plan['cases']:
  start=time.monotonic()
  try:
   p=subprocess.run([str(exe),'stops-cylinder',str(case['mode']),str(case['n']),str(case['scale']),str(case['pose']),str(case['radius'])],capture_output=True,text=True,timeout=20)
   row=dict(case,status='pass' if p.returncode==0 and 'STEP faults []' in p.stdout and 'G1 max_gap' in p.stdout else 'error',returncode=p.returncode,stdout=p.stdout,stderr=p.stderr)
  except subprocess.TimeoutExpired as e:
   row=dict(case,status='timeout',stdout=(e.stdout or b'').decode(),stderr=(e.stderr or b'').decode())
  row['seconds']=time.monotonic()-start;rows.append(row)
  (new/f'{label}-results.json').write_text(json.dumps(dict(rows=rows,executable_sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),plan_sha256=hashlib.sha256((new/'plan.json').read_bytes()).hexdigest()),indent=2)+'\n')
  print(label,case,row['status'],flush=True)
  if label=='candidate':assert row['status']=='pass',row
 if label=='baseline':assert all(r['status']!='pass' for r in rows)
 if label=='candidate':
  (new/'wide').mkdir(exist_ok=True)
  (new/'wide/results.json').write_bytes((new/'candidate-results.json').read_bytes())
  checker=Path('crates/bench/results/mixed-four-way-continuation-20261216/check_occt.py').read_text().replace('len(rows)==21','len(rows)==9').replace('f"sphere-', 'f"stops-cylinder-')
  (new/'check_occt.py').write_text(checker)
  subprocess.run(['python3',str(new/'check_occt.py'),str(new)],check=True)
print('NEW CYLINDER FANS 9/9 AND OCCT9/9; BASELINE0/9',flush=True)

subprocess.run(['python3','-u','/tmp/forge-analytic-publish.py'],check=True)
