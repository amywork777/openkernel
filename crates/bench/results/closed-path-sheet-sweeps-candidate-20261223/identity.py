"""Pins, byte identity and repeatability of the candidate run. argv: run folder, folder of the trial build's outputs."""
import hashlib,json,sys
from pathlib import Path
R=Path(__file__).resolve().parents[4];B=R/'crates/bench/results';W,T=map(Path,sys.argv[1:3]);E=Path.home()/'.openkernel-evidence'
h=lambda p:hashlib.file_digest(open(p,'rb'),'sha256').hexdigest()
F={k:json.loads((B/f'closed-path-sheet-sweeps{s}-20261223/freeze.json').read_text()) for k,s in(('baseline',''),('v1','-supplement'),('v2','-supplement-v2'))}
out={'pins':{},'archives':{}}
for k,f in F.items():
 d=B/f"closed-path-sheet-sweeps{dict(baseline='',v1='-supplement',v2='-supplement-v2')[k]}-20261223"
 pins={**f['files'],**f.get('fixture',{})};bad=[n for n,x in pins.items() if h(d/n if k!='baseline' and not n.startswith('crates/') else R/n)!=x]
 out['pins'][k]={'checked':len(pins),'different':bad};a=f['raw_archive'];out['archives'][k]=h(E/a['name'])==a['sha256']
out['freeze_sha256']={k:h(B/f'closed-path-sheet-sweeps{s}-20261223/freeze.json') for k,s in(('baseline',''),('v1','-supplement'),('v2','-supplement-v2'))}
b=F['baseline']['baseline'];out['frozen_baseline_files']={'pinned':len(b),'different':[n for n,x in b.items() if h(W/'frozen'/n)!=x]}
def same(a,b,skip=()):
 A,Z=({p.name:p for p in x.iterdir() if p.is_file() and p.name not in skip} for x in(a,b))
 return {'files':len(A),'only_one_side':sorted(A.keys()^Z.keys()),'different':[n for n in sorted(A.keys()&Z.keys()) if h(A[n])!=h(Z[n])]}
out['repeat_against_trial_build']={n:same(W/n,T/t,('referee.json',)) for n,t in(('frozen','fr0'),('offgrid','og0'),('supplement','sup0'))}
out['gate_binaries']={n:h(R/'target/release/examples'/n) for n in('closed_path_sheet_sweeps','closed_path_sheet_supplement','closed_path_sheet_offgrid')}
print(json.dumps(out,indent=1))
