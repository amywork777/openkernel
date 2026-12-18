from pathlib import Path
import subprocess,re,json,shlex
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');old=r/'crates/bench/results/rational-boundary-sheets-20261217'
source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=r,text=True).strip()
base='aa80f67e3adee870023659b77a6988e6656474b1'
assert not subprocess.check_output(['git','status','--porcelain'],cwd=r,text=True).strip()
coord=(r/'COORDINATION.md').read_text()
assert '**Amy explicitly releases the publication window to Sheets for milestone `f012e3c`.**' in coord
assert '**Amy explicitly releases the publication window to Sheets for milestone `f012e3c`.**' in subprocess.check_output(['git','show',base+':COORDINATION.md'],cwd=r,text=True)
assert subprocess.check_output(['git','rev-parse','origin/main'],cwd=r,text=True).strip()==base
assert not json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text())['active']
parts=['core0','core1','core2','core3','core4','exchange_new','exchange_coons','exchange_ruled','exchange_guided','exchange_revolutions','exchange0','exchange1a','exchange1b','exchange1c','exchange2','controls1','controls2','controls0']
guard='test "$(git rev-parse HEAD)" = '+source+' && test -z "$(git status --porcelain)"'
for part in parts:
 if part=='exchange_new':
  commands=['cargo run -p openkernel-bench --release --locked --example rational_guide_translations -- .referee/rational-guide-translations','/usr/bin/python3 crates/bench/results/rational-guide-translations-20261218/referee.py']
 else:
  oldpart='exchange_new' if part=='exchange_coons' else part
  lines=(old/(oldpart+'-gates.sh')).read_text().splitlines()
  line=next(x for x in lines if x.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
  commands=[x for x in shlex.split(line)[2:] if not x.startswith('test ') and x!='git rev-parse HEAD']
  if part=='core3':commands=[c.replace('--test sheet_rational_boundaries','--test sheet_rational_guide_translations --test sheet_rational_boundaries') for c in commands]
 args=[guard,'git rev-parse HEAD']
 for command in commands:args.extend([guard,command,guard])
 s='#!/bin/bash\nset -euo pipefail\ncd '+str(r)+'\nexport CARGO_INCREMENTAL=0\nexport PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python\npython3 crates/bench/results/practical-surfacing-20261216/gates.py '+' '.join(map(shlex.quote,args))+'\n'+guard+'\necho RATIONAL_GUIDE_TRANSLATIONS_'+part.upper()+'_PASS\n'
 Path('/tmp/forge-rational-guide-translations-'+part+'-gates.sh').write_text(s)
m=dict(source=source,base=base,batches=parts,model_integration_groups=[re.findall(r'--test ([\w_]+)',Path('/tmp/forge-rational-guide-translations-core'+str(i)+'-gates.sh').read_text()) for i in [1,2,3]])
assert sorted(sum(m['model_integration_groups'],[]))==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
Path('/tmp/forge-rational-guide-translations-manifest.json').write_text(json.dumps(m,indent=2))
print(source,base,parts)
