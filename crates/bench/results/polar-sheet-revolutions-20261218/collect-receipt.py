from pathlib import Path
import json,shutil,subprocess,re,hashlib,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');d=r/'crates/bench/results/polar-sheet-revolutions-20261218'
def git(*args):return subprocess.check_output(['git',*args],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
m=json.loads(Path('/tmp/forge-polar-revolutions-manifest.json').read_text())
assert git('rev-parse','HEAD')==m['source'] and not git('status','--porcelain')
assert git('rev-parse','origin/main')==m['base']
assert git('merge-base',m['source'],m['base'])==m['base']
logs=[]
for part in m['batches']:
 p=Path('/tmp/forge-polar-revolutions-'+part+'-gates.log');text=p.read_text()
 assert 'POLAR_REVOLUTIONS_'+part.upper()+'_PASS' in text and m['source'] in text
 logs.append(text)
text='\n'.join(logs)
rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)))
assert rust==1212 and not re.findall(r'test result: ok\. \d+ passed; \d+ failed; ([1-9]\d*) ignored;',text)
assert re.findall(r'(\d+) passed, (\d+) skipped',text)==[('315','2')]
before=json.loads((d/'baseline-88a5ace/native.json').read_text())
raw=r/'.referee/polar-revolutions-final'
after=json.loads((raw/'native.json').read_text());refs=json.loads((raw/'referee.json').read_text())
assert len(before)==len(after)==len(refs)==24
assert all(x['accepted'] for x in refs)
assert all(x['step_readback'] and x['xt_readback'] for x in after)
for a,b in zip(before,after):
 for k in ['key','scale','reverse','mode','posed']:assert a[k]==b[k],k
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'));assert len(wheels)==1
wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
 names=[p for p in z.namelist() if p.endswith('.so')];assert len(names)==1
 assert hashlib.sha256(z.read(names[0])).hexdigest()==installed
assert shutil.disk_usage(r).free>20*1024**3
for part in m['batches']:
 shutil.copy('/tmp/forge-polar-revolutions-'+part+'-gates.sh',d/(part+'-gates.sh'))
for name in ['native.json','referee.json']:shutil.copy(raw/name,d/('candidate-'+name))
shutil.copy('/tmp/prepare-polar-revolution-gates.py',d/'prepare-gates.py')
shutil.copy('/tmp/forge-polar-revolutions-manifest.json',d/'batch-manifest.json')
shutil.copy('/tmp/forge-polar-revolutions-exchange2-timeout-excluded.log',d/'excluded-incomplete-exchange2.log')
(d/'full-gates.log').write_text(text)
report=dict(status='fully_validated_local_candidate_awaiting_publication_permission',source=m['source'],source_tree=m['source_tree'],base=m['base'],
baseline_freeze_commit=git('rev-parse','7e11cad'),baseline_accepted=0,accepted=24,
rust_tests=rust,rust_ignored=0,python_passed=315,python_skipped=2,batches=m['batches'],all_prior_commands_preserved=True,
budgets=dict(position=1e-6,relative_area=1e-7,quadrature_relative_convergence=1e-9,unchanged_prior_normalized_jets=1e-7),
maxima={key:max(x[key] for x in refs) for key in ['occt_position_error','occt_area_error','native_area_error']},
wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,
resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,
disk_floor_checked_before_each_guarded_command_bytes=20*1024**3,free_bytes_at_receipt=shutil.disk_usage(r).free),
full_gates_sha256=sha(d/'full-gates.log'),artifact_sha256={p.name:sha(p) for p in sorted(raw.iterdir()) if p.suffix in ['.step','.x_t']},
production_files=git('diff','--name-only',m['base'],m['source'],'--','crates/model/src','crates/step/src').splitlines(),
publication_authorized=False,published=False,
scope='Physical boundary topology of full NURBS revolutions with endpoint poles; exact complete-control-hull classifier reused. Periodic STEP full-support decoder also accepts two proven collapsed poles. No new solid/offset/global regularity/intersection guarantees; no external XT interoperability claim.',
excluded_attempts=['Original baseline referee.json has a unit observation error and is superseded by referee-corrected.json over unchanged inputs.',
'The multi-batch shell timed out partway through exchange2. Its incomplete exchange2 log is archived, excluded, and replaced by a complete fresh exchange2 rerun on unchanged guarded source. Earlier completed batches remain valid. Focused checks are excluded from full Rust count.'],
publication_condition='No push is authorized by this receipt. Existing Sheets permission only covered refined-fill. Obtain coordination; fetch before publication. If main moves, rebase and rerun all full gates before non-force push.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
(d/'README.md').write_text((d/'README.md').read_text()+"""
Final combined-source validation passed all 29 fresh, source-guarded batches on 783ff5e above published 88a5ace. Counts are 1,212 Rust tests (zero ignored) and 315 Python tests (two skips), with a rebuilt wheel verified against the installed extension. All 28 preceding control batches were preserved. The 24 new independent cases and all STEP/XT native readbacks passed unchanged tolerances. One runner timeout interrupted exchange2; the incomplete evidence is excluded and a complete fresh rerun passed.

This is a fully validated LOCAL candidate only. No push or new publication authorization is implied. See validation.json and full-gates.log for evidence and explicit limitations.
""")
print(json.dumps({k:report[k] for k in ['status','source','rust_tests','python_passed','maxima','wheel_sha256']},indent=2))
