"""Parked dense one-sided D2 regression: expected to fail on the frozen baseline."""
import gzip,json
from pathlib import Path
root=Path(__file__).resolve().parent
rows=json.loads(gzip.decompress((root/'native-observations.json.gz').read_bytes()))
failures=[]
for row in rows:
 for stage in row['stages']:
  maximum=max(o['error'][2] for o in stage['observations'])
  print(row['key'],stage['stage'],'D2',maximum,'limit',1e-7,flush=True)
  if maximum>=1e-7:failures.append((row['key'],stage['stage'],maximum))
assert not failures,failures
