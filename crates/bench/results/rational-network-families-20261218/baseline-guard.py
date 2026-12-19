import subprocess,hashlib
from pathlib import Path
assert subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()=='919ca75d3fbfcf0db4714745689d4a2a5366828c'
assert hashlib.sha256(subprocess.check_output(["git","diff","--binary"])).hexdigest()=='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
for p,h in {'crates/bench/examples/rational_network_families.rs': 'eff04623f68c2651f6c49e70f378e8eb3dc533e3add8dbb19be7097af9afe830', 'crates/bench/results/rational-network-families-20261218/frozen.json': '23a9862f508f89f7b9c279ac7fb43f058867dc2c0cd9b5f1399d5b3ec2052e07', 'crates/bench/results/rational-network-families-20261218/referee.py': '158ba468e4f42d17dc337ec4dd690415ac1b3c7a83599cf8f55d8ae75c60c52d', 'crates/model/tests/sheet_rational_network_families.rs': '274b84470442ec2dc7ef0786f1b46159b9d5182b9dfb222b081389ddf82f913f'}.items(): assert hashlib.sha256(Path(p).read_bytes()).hexdigest()==h,p
