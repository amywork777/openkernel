from pathlib import Path
import subprocess,shlex,json,re
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
def git(*args):return subprocess.check_output(['git',*args],cwd=r,text=True).strip()
source=git('rev-parse','HEAD');base=git('rev-parse','origin/main')
assert not git('status','--porcelain')
assert base=='d990a6697860187ceb6e0bc3c81e485bf25d94c8'
coord=git('show','origin/main:COORDINATION.md')
assert '## Import releases publication window back to Sheets' in coord
assert coord.rfind('Import now explicitly releases')>coord.rfind('Import retains the window')

old=r/'crates/bench/results/transposed-polar-imports-20261219'
parts=json.loads((old/'batch-manifest.json').read_text())['batches']+['core_polar_windows','exchange_polar_windows']
guard='test "$(git rev-parse HEAD)" = '+source+' && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = '+base
prior=[];current=[];groups=[]
for part in parts:
 if part=='core_polar_windows':
  commands=['cargo test -p openkernel-model --all-features --release --locked --test sheet_polar_windows']
 elif part=='exchange_polar_windows':
  commands=['cargo run -p openkernel-bench --release --locked --example polar_support_windows -- .referee/polar-support-windows-final','/usr/bin/python3 crates/bench/results/polar-support-windows-20261219/referee.py .referee/polar-support-windows-final']
 else:
  line=next(x for x in (old/(part+'-gates.sh')).read_text().splitlines() if x.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
  commands=[x for x in shlex.split(line)[2:] if not x.startswith('test ') and x!='git rev-parse HEAD']
  prior+=commands
 current+=commands
 if part.startswith('core'):groups.extend(re.findall(r'--test (\w+)',' '.join(commands)))
 args=[guard,'git rev-parse HEAD']
 for command in commands:args.extend([guard,command,guard])
 script='#!/bin/bash\nset -euo pipefail\ncd '+str(r)+'\nexport PATH=/Users/amyzhou/.cargo/bin:$PATH\nexport CARGO_INCREMENTAL=0 RUST_TEST_THREADS=4 PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python\npython3 crates/bench/results/practical-surfacing-20261216/gates.py '+' '.join(map(shlex.quote,args))+'\n'+guard+'\necho POLAR_WINDOWS_'+part.upper()+'_PASS\n'
 Path('/tmp/forge-polar-windows-'+part+'-gates.sh').write_text(script)
assert sorted(groups)==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
assert all(c in current for c in prior)
m=dict(source=source,source_tree=git('rev-parse','HEAD^{tree}'),base=base,batches=parts,all_prior_commands_preserved=True,publication_authorized=True,pre_rebase_archive='/tmp/polar-windows-pre-rebase-20261219-134500',import_post_validation_required=True)
Path('/tmp/forge-polar-windows-manifest.json').write_text(json.dumps(m,indent=2)+'\n')
print(json.dumps(m),flush=True)
