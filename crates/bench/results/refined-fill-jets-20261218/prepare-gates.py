from pathlib import Path
import subprocess,re,json,shlex
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');old=r/'crates/bench/results/rational-guide-families-20261218'
source=subprocess.check_output(['git','rev-parse','HEAD'],cwd=r,text=True).strip();base=subprocess.check_output(['git','rev-parse','origin/main'],cwd=r,text=True).strip()
assert not subprocess.check_output(['git','status','--porcelain'],cwd=r,text=True).strip()
assert subprocess.check_output(['git','merge-base',source,base],cwd=r,text=True).strip()==base
assert 'FILLET owns the next publication turn' in subprocess.check_output(['git','show',base+':COORDINATION.md'],cwd=r,text=True)
hold=json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text());assert hold['active'] and hold['owner']=='Fillet' and hold['handoff_commit']=='e1c2a45e8ab50d95c989dcc4106696f6c0fe2559'
parts=['core0','core1','core2','core3','core4','exchange_new','exchange_guide_families','exchange_network_families','exchange_networks','exchange_multiple','exchange_shapes','exchange_reversal','exchange_unclamped','exchange_unpaired','exchange_translations','exchange_coons','exchange_ruled','exchange_guided','exchange_revolutions','exchange0','exchange1a','exchange1b','exchange1c','exchange2','controls1','controls2','controls0','exchange_sweeps']
guard='test "$(git rev-parse HEAD)" = '+source+' && test -z "$(git status --porcelain)"'
prior=[];current=[]
for part in parts:
 if part=='exchange_new':commands=['cargo run -p openkernel-bench --release --locked --example refined_fill_jets -- .referee/refined-fill-jets','/usr/bin/python3 crates/bench/results/refined-fill-jets-20261218/referee.py']
 else:
  oldpart='exchange_new' if part=='exchange_guide_families' else part
  line=next(x for x in (old/(oldpart+'-gates.sh')).read_text().splitlines() if x.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
  commands=[x for x in shlex.split(line)[2:] if not x.startswith('test ') and x!='git rev-parse HEAD'];prior+=commands
  if part=='core3':commands=[c.replace('--test sheet_rational_guide_families','--test sheet_refined_fill_jets --test sheet_rational_guide_families') for c in commands]
 current+=commands
 args=[guard,'git rev-parse HEAD']
 for command in commands:args.extend([guard,command,guard])
 s='#!/bin/bash\nset -euo pipefail\ncd '+str(r)+'\nexport CARGO_INCREMENTAL=0\nexport RUST_TEST_THREADS=4\nexport PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python\npython3 crates/bench/results/practical-surfacing-20261216/gates.py '+' '.join(map(shlex.quote,args))+'\n'+guard+'\necho REFINED_FILL_'+part.upper()+'_PASS\n'
 Path('/tmp/forge-refined-fill-'+part+'-gates.sh').write_text(s)
m=dict(source=source,base=base,publication_hold=True,publication_authorized=False,batches=parts,all_prior_commands_preserved=all(c in [x.replace('--test sheet_refined_fill_jets ','') for x in current] for c in prior),model_integration_groups=[re.findall(r'--test ([\w_]+)',Path('/tmp/forge-refined-fill-core'+str(i)+'-gates.sh').read_text()) for i in [1,2,3]])
assert m['all_prior_commands_preserved'];assert sorted(sum(m['model_integration_groups'],[]))==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
Path('/tmp/forge-refined-fill-manifest.json').write_text(json.dumps(m,indent=2));print(source,base,parts)
