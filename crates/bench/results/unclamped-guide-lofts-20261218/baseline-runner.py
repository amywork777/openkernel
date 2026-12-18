import subprocess,re,json,hashlib
from pathlib import Path
for package,target in [('openkernel-geom','curve_reparameterization'),('openkernel-model','sheet_unclamped_parameters')]:
 p=subprocess.run(['cargo','test','-p',package,'--release','--all-features','--locked','--test',target],text=True,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
 print(p.stdout,flush=True)
 assert p.returncode==101 and 'test result: FAILED. 0 passed; 1 failed;' in p.stdout,(package,p.returncode)
 if package=='openkernel-geom':assert 'left: Interval { low: 0.40000000000000036, high: 2.5999999999999996 }' in p.stdout or 'assertion `left == right` failed' in p.stdout
 else:assert 'guide' in p.stdout.lower()
subprocess.run(['cargo','run','-p','openkernel-bench','--release','--locked','--example','unclamped_guide_lofts','--','.referee/unclamped-guide-lofts','--record-baseline'],check=True)
rows=json.loads(Path('.referee/unclamped-guide-lofts/cases.json').read_text());assert len(rows)==24 and not any(r['accepted'] for r in rows)
subprocess.run(['/usr/bin/python3','crates/bench/results/unclamped-guide-lofts-20261218/referee.py','--analytic-only'],check=True)
print('FROZEN_UNCLAMPED_BASELINE_COMPLETE: 2 compiled expected failures; 0/24 constructors accepted; 24 independent analytic references',flush=True)
