import subprocess,re
from pathlib import Path
R=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');A=R/'crates/model/src/along.rs';S=R/'crates/model/src/sheet/sweeping.rs';K=Path('/tmp/forge-closed-path-prod')
M=[('closing turn left in',S,'twist.point(t).x - turn * t','twist.point(t).x'),('closing turn the wrong way',S,'twist.point(t).x - turn * t','twist.point(t).x + turn * t'),('curvature jumps ignored',A,'const JUMP: f64 = 1e-6','const JUMP: f64 = 1e9'),('slight corners allowed',A,'const CORNER: f64 = 1e-6','const CORNER: f64 = 0.05'),('tight bends allowed',S,'    forwards(&section, &round, &placed)?;\n','')]
try:
 for name,f,a,b in M:
  t=f.read_text();assert t.count(a)==1,(name,t.count(a));f.write_text(t.replace(a,b))
  r=subprocess.run([str(K/'run.sh'),'cargo','test','--release','-p','openkernel-model','--test','sheet_closed_sweeps','--no-fail-fast'],stdout=subprocess.PIPE,stderr=subprocess.STDOUT,text=True).stdout
  f.write_text(t);print(name,'->',re.findall(r'^test (\w+) \.\.\. FAILED',r,re.M) or 'NOT NOTICED '+r[-300:],flush=True)
finally:
 for f in(A,S):f.write_text((K/'keep'/f.name).read_text())
