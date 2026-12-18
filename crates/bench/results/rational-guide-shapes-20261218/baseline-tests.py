import subprocess,json
from pathlib import Path
folder=Path('crates/bench/results/rational-guide-shapes-20261218')
p=subprocess.run(['cargo','test','-p','openkernel-model','--release','--locked','--all-features','--test','sheet_rational_guide_shapes'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
(folder/'regressions-baseline.log').write_text(p.stdout)
assert p.returncode==101 and 'test result: FAILED. 0 passed; 2 failed;' in p.stdout and 'could not compile' not in p.stdout,(p.returncode,p.stdout[-3000:])
(folder/'baseline-tests.json').write_text(json.dumps(dict(target='sheet_rational_guide_shapes',exit_code=p.returncode,compiled_regression_failures=2),indent=2)+'\n')
print('Observed two compiled regression failures on published main')
