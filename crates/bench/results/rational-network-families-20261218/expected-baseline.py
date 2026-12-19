import subprocess,json
from pathlib import Path
p=subprocess.run(['cargo','test','-p','openkernel-model','--release','--locked','--all-features','--test','sheet_rational_network_families'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True)
d=Path('crates/bench/results/rational-network-families-20261218');(d/'regressions-baseline.log').write_text(p.stdout)
assert p.returncode==101 and 'test result: FAILED. 1 passed; 1 failed;' in p.stdout and 'could not compile' not in p.stdout,(p.returncode,p.stdout[-2500:])
(d/'baseline-tests.json').write_text(json.dumps(dict(compiled=True,passed=1,failed=1),indent=2)+'\n');print('Compiled baseline: positive regression failed; invalid-input control passed.')
