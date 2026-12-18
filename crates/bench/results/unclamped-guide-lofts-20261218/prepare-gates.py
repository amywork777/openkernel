from pathlib import Path
import subprocess,re,json,shlex
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');old=r/'crates/bench/results/unpaired-rational-coons-20261218'
source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=r,text=True).strip();base=subprocess.check_output(['git','rev-parse','origin/main'],cwd=r,text=True).strip()
assert not subprocess.check_output(['git','status','--porcelain'],cwd=r,text=True).strip()
assert subprocess.check_output(['git','merge-base',source,base],cwd=r,text=True).strip()==base
assert 'Sheets owns the next publication turn.' in subprocess.check_output(['git','show',base+':COORDINATION.md'],cwd=r,text=True)
assert not json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text())['active']
parts=['core0','core1','core2','core3','core4','exchange_new','exchange_unpaired','exchange_translations','exchange_coons','exchange_ruled','exchange_guided','exchange_revolutions','exchange0','exchange1a','exchange1b','exchange1c','exchange2','controls1','controls2','controls0','exchange_sweeps']
guard='test "$(git rev-parse HEAD)" = '+source+' && test -z "$(git status --porcelain)"'
prior=[];current=[]
for part in parts:
 if part=='exchange_new':commands=['cargo run -p openkernel-bench --release --locked --example unclamped_guide_lofts -- .referee/unclamped-guide-lofts','/usr/bin/python3 crates/bench/results/unclamped-guide-lofts-20261218/referee.py']
 elif part=='exchange_sweeps':commands=['cargo run -p openkernel-bench --release --locked --example periodic_sheet_sweeps -- .referee/periodic-sheet-sweeps','/usr/bin/python3 crates/bench/results/periodic-sheet-sweeps-20261217/referee.py']
 else:
  oldpart='exchange_new' if part=='exchange_unpaired' else part
  line=next(x for x in (old/(oldpart+'-gates.sh')).read_text().splitlines() if x.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
  commands=[x for x in shlex.split(line)[2:] if not x.startswith('test ') and x!='git rev-parse HEAD']
  prior+=commands
  if part=='core3':commands=[c.replace('--test sheet_unpaired_rational_coons','--test sheet_unclamped_parameters --test sheet_unpaired_rational_coons') for c in commands]
 current+=commands
 args=[guard,'git rev-parse HEAD']
 for command in commands:args.extend([guard,command,guard])
 s='#!/bin/bash\nset -euo pipefail\ncd '+str(r)+'\nexport CARGO_INCREMENTAL=0\nexport PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python\npython3 crates/bench/results/practical-surfacing-20261216/gates.py '+' '.join(map(shlex.quote,args))+'\n'+guard+'\necho UNCLAMPED_'+part.upper()+'_PASS\n'
 Path('/tmp/forge-unclamped-'+part+'-gates.sh').write_text(s)
m=dict(source=source,base=base,batches=parts,all_prior_commands_preserved=all(c in [x.replace('--test sheet_unclamped_parameters ','') for x in current] for c in prior),model_integration_groups=[re.findall(r'--test ([\w_]+)',Path('/tmp/forge-unclamped-core'+str(i)+'-gates.sh').read_text()) for i in [1,2,3]])
assert m['all_prior_commands_preserved']
assert sorted(sum(m['model_integration_groups'],[]))==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
Path('/tmp/forge-unclamped-manifest.json').write_text(json.dumps(m,indent=2));print(source,base,parts)
