import subprocess,json
from pathlib import Path
folder=Path('crates/bench/results/reversed-unclamped-rails-20261218')
results=[]
for package,target in [('openkernel-geom','curve_reversal'),('openkernel-model','sheet_reversed_unclamped')]:
 p=subprocess.run(['cargo','test','-p',package,'--release','--locked','--all-features','--test',target],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
 (folder/(target+'-baseline.log')).write_text(p.stdout)
 assert p.returncode==101 and 'test result: FAILED. 0 passed; 1 failed;' in p.stdout,(target,p.returncode,p.stdout[-2500:])
 assert 'could not compile' not in p.stdout
 results.append(dict(package=package,target=target,exit_code=p.returncode,compiled_regression_failures=1))
(folder/'baseline-tests.json').write_text(json.dumps(results,indent=2)+'\n');print(results)
