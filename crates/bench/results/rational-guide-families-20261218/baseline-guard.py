import subprocess,hashlib
from pathlib import Path
assert subprocess.check_output(["git","rev-parse","HEAD"],text=True).strip()=='ebabc754073d1b5fb4b74d5b485d17b4c048985d'
assert hashlib.sha256(subprocess.check_output(["git","diff","--binary"])).hexdigest()=='e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855'
for p,h in {'crates/bench/examples/rational_guide_families.rs': 'ea923ed1a228c91326a5bd65edd904d615a513703e6da6f8a55a8534104722b3', 'crates/bench/results/rational-guide-families-20261218/frozen.json': 'd9efb3efb2f1cd0ed35194c4973bc6d043b43f9bf6cbecfa279c80b151d80077', 'crates/bench/results/rational-guide-families-20261218/referee.py': '3c8135c2d37d8f3e3ad9d254c98b8d10dd3aeb2fe43ce456671727953644e0ec', 'crates/model/tests/sheet_rational_guide_families.rs': 'b661cc4f310ba4321555023d3d6b9d7b0f1c9e0e9b21bb49a678ed4f6395e26d'}.items(): assert hashlib.sha256(Path(p).read_bytes()).hexdigest()==h,p
