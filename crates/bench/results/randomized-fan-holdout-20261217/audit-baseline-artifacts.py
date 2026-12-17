from pathlib import Path
import ast,json,hashlib,subprocess,os,time,re
root=Path('/tmp/openkernel-fan-holdout');out=root/'.referee/randomized-fan-holdout-20261217';receipt=root/'crates/bench/results/randomized-fan-holdout-20261217'
env=dict(os.environ)
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
metadata=json.loads((out/'baseline-binary.json').read_text());assert sha(out/'baseline-frozen')==metadata['sha256']
fn=next(n for n in ast.parse(Path('/tmp/forge-holdout-measure.py').read_text()).body if isinstance(n,ast.FunctionDef) and n.name=='evaluate');exec(compile(ast.Module(body=[fn],type_ignores=[]),'original-evaluator','exec'),globals())
plan=json.loads((receipt/'plan.json').read_text());cases={c['id']:c for c in plan['discovery']};raw=out/'baseline-discovery.json';rows=[]
for original in json.loads(raw.read_text())['rows']:
 if original['status']!='pass':continue
 row=evaluate(out/'baseline-frozen',cases[original['id']],'baseline');assert row['status']=='pass',row
 assert row['stdout']==original['stdout'],row['id']
 for ext in ['step','xt']:
  assert (out/(original['id']+'.'+ext)).read_bytes()==(out/('baseline-'+original['id']+'.'+ext)).read_bytes(),(row['id'],ext)
 rows.append(row);print('BASELINE_ARTIFACT_REPLAY_BYTE_EXACT',row['id'],flush=True)
assert len(rows)==8
(out/'baseline-discovery-artifact-audit.json').write_text(json.dumps(dict(original_report_sha256=sha(raw),frozen_binary=metadata,scope='Post-run artifact audit. Frozen original baseline rerun on its eight passing inputs; stdout and STEP/XT bytes equal original unprefixed artifacts. Original baseline report unchanged.',rows=rows),indent=2)+'\n')
