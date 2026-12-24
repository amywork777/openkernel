import json,subprocess,sys
from pathlib import Path
R=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');t=sorted(p.stem for p in (R/'crates/model/tests').glob('*.rs') if p.stem.startswith('sheet_') or p.stem in('along','sweep','loft','mass','facet','spline_mesh','periodic_trims','wide_rims'))
j=[[['cargo','test','--release','-p','openkernel-model','--no-fail-fast']+[a for n in t for a in('--test',n)],[0,101],3600],[['cargo','clippy','--release','-p','openkernel-bench','--examples','--','-D','warnings'],[0,101],900],[['cargo','fmt','--all','--','--check'],[0,1],120]]
print(len(t),'test files');subprocess.run([sys.executable,'-B',str(R/'crates/bench/results/closed-path-sheet-sweeps-supplement-v2-20261223/run.py'),sys.argv[1],json.dumps(j)],check=True,cwd=R)
