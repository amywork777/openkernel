from pathlib import Path
import subprocess,shlex,json,re
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=r,text=True).strip()
base=subprocess.check_output(['git','rev-parse','origin/main'],cwd=r,text=True).strip()
assert not subprocess.check_output(['git','status','--porcelain'],cwd=r,text=True).strip()
assert base=='778135403049b8afc7b9c39070760b98991a80f2'
old=r/'crates/bench/results/polar-sheet-revolutions-20261218'
parts=json.loads((old/'batch-manifest.json').read_text())['batches']+['exchange_unclamped_poles']
guard='test "$(git rev-parse HEAD)" = '+source+' && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = '+base
prior=[];current=[];groups=[]
for part in parts:
 if part=='exchange_unclamped_poles':
  commands=['cargo run -p openkernel-bench --release --locked --example unclamped_polar_revolutions -- .referee/unclamped-polar-revolutions-final',
            '/usr/bin/python3 crates/bench/results/unclamped-polar-revolutions-20261218/referee.py .referee/unclamped-polar-revolutions-final']
 else:
  line=next(x for x in (old/(part+'-gates.sh')).read_text().splitlines() if x.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
  commands=[x for x in shlex.split(line)[2:] if not x.startswith('test ') and x!='git rev-parse HEAD'];prior+=commands
  if part=='core3':commands=[c.replace('--test sheet_polar_revolutions','--test sheet_unclamped_polar_revolutions --test sheet_polar_revolutions') for c in commands]
 current+=commands
 if part in ['core1','core2','core3']:groups.extend(re.findall(r'--test (\w+)',' '.join(commands)))
 args=[guard,'git rev-parse HEAD']
 for command in commands:args.extend([guard,command,guard])
 script='#!/bin/bash\nset -euo pipefail\ncd '+str(r)+'\nexport PATH=/Users/amyzhou/.cargo/bin:$PATH\nexport CARGO_INCREMENTAL=0 RUST_TEST_THREADS=4 PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python\npython3 crates/bench/results/practical-surfacing-20261216/gates.py '+' '.join(map(shlex.quote,args))+'\n'+guard+'\necho UNCLAMPED_POLAR_'+part.upper()+'_PASS\n'
 Path('/tmp/forge-unclamped-polar-'+part+'-gates.sh').write_text(script)
assert sorted(groups)==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
assert all(c in [x.replace('--test sheet_unclamped_polar_revolutions ','') for x in current] for c in prior)
m=dict(source=source,source_tree=subprocess.check_output(['git','rev-parse','HEAD^{tree}'],cwd=r,text=True).strip(),base=base,batches=parts,all_prior_commands_preserved=True,publication_authorized=True)
Path('/tmp/forge-unclamped-polar-manifest.json').write_text(json.dumps(m,indent=2)+'\n')
print(json.dumps(m))
