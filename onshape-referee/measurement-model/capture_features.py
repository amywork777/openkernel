import json,subprocess,sys
from pathlib import Path
sys.path.insert(0,'onshape-referee');import trial,noise
folder=Path('.referee/measurement-model');folder.mkdir(exist_ok=True)
p=json.loads(Path('onshape-referee/subsets/trial-02-subset-01.plan.json').read_text());obs=list(noise.read(Path('onshape-referee/subsets/trial-02-subset-01-resume.jsonl')));rows=[]
for i,(r,o) in enumerate(zip(trial.cases(p),obs)):
 q=subprocess.run(['/tmp/ok-measure-probe-01',r[4],*map(str,r[5]),'parasolid-compat','model-features'],capture_output=True,text=True,timeout=60)
 assert q.returncode==0,(i,q.stderr)
 rows.append(dict(identity=r[:6],baseline=r[8],native=o[6],features=[list(map(float,s.split())) for s in q.stdout.splitlines()]))
 (folder/'features-01.json').write_text(json.dumps(rows));print(i,flush=True)
