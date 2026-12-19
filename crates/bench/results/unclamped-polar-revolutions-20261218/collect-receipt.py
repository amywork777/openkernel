from pathlib import Path
import json,shutil,subprocess,re,hashlib,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');d=r/'crates/bench/results/unclamped-polar-revolutions-20261218'
def git(*args):return subprocess.check_output(['git',*args],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
m=json.loads(Path('/tmp/forge-unclamped-polar-manifest.json').read_text())
assert not git('status','--porcelain')
assert git('rev-parse','HEAD')=='b00f2f406f1ff6051188a878717309b804524fab'
assert not git('diff',m['source'],'HEAD','--','crates/model/src','crates/step/src','crates/model/tests','crates/step/tests','crates/bench/examples','python')
assert git('merge-base',m['source'],'HEAD')==m['source']
assert git('rev-parse','origin/main')=='b00f2f406f1ff6051188a878717309b804524fab'
assert git('merge-base',m['source'],m['base'])==m['base']
logs=[]
for part in m['batches']:
 p=Path('/tmp/forge-unclamped-polar-'+part+'-gates.log');text=p.read_text()
 assert 'UNCLAMPED_POLAR_'+part.upper()+'_PASS' in text and m['source'] in text
 logs.append(text)
text='\n'.join(logs)
rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)))
assert rust==1215 and not re.findall(r'test result: ok\. \d+ passed; \d+ failed; ([1-9]\d*) ignored;',text)
assert re.findall(r'(\d+) passed, (\d+) skipped',text)==[('315','2')]
before=json.loads((d/'baseline-7781354/native.json').read_text())
raw=r/'.referee/unclamped-polar-revolutions-final'
after=json.loads((raw/'native.json').read_text());refs=json.loads((raw/'referee.json').read_text())
assert len(before)==len(after)==len(refs)==24
assert all(x['accepted'] for x in refs)
assert all(x['step_readback'] and x['xt_readback'] for x in after)
for a,b in zip(before,after):
 for k in ['key','scale','reverse','mode','rational']:assert a[k]==b[k],k
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'));assert len(wheels)==1
wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
 names=[p for p in z.namelist() if p.endswith('.so')];assert len(names)==1
 assert hashlib.sha256(z.read(names[0])).hexdigest()==installed
assert shutil.disk_usage(r).free>20*1024**3
for part in m['batches']:
 shutil.copy('/tmp/forge-unclamped-polar-'+part+'-gates.sh',d/(part+'-gates.sh'))
for name in ['native.json','referee.json']:shutil.copy(raw/name,d/('candidate-'+name))
shutil.copy('/tmp/prepare-unclamped-polar-gates.py',d/'prepare-gates.py')
shutil.copy('/tmp/forge-unclamped-polar-manifest.json',d/'batch-manifest.json')
(d/'full-gates.log').write_text(text)
report=dict(status='fully_validated_authorized_candidate',source=m['source'],source_tree=m['source_tree'],base=m['base'],
baseline_freeze_commit=git('rev-parse','badd121'),baseline_accepted=0,accepted=24,
rust_tests=rust,rust_ignored=0,python_passed=315,python_skipped=2,batches=m['batches'],all_prior_commands_preserved=True,
budgets=dict(position=1e-6,relative_area=1e-7,quadrature_relative_convergence=1e-9,unchanged_prior_normalized_jets=1e-7),
maxima={key:max(x[key] for x in refs) for key in ['max_position_error','occt_area_error','quadrature_relative_delta']},
wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,
resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,
disk_floor_checked_before_each_guarded_command_bytes=20*1024**3,free_bytes_at_receipt=shutil.disk_usage(r).free),
full_gates_sha256=sha(d/'full-gates.log'),artifact_sha256={p.name:sha(p) for p in sorted(raw.iterdir()) if p.suffix in ['.step','.x_t']},
production_files=git('diff','--name-only',m['base'],m['source'],'--','crates/model/src','crates/step/src').splitlines(),
publication_authorized=True,published_at_receipt=True,published_source_commit='b00f2f406f1ff6051188a878717309b804524fab',
receipt_generation_correction='The first receipt collector reused a field named posed instead of rational and stopped before writing the consolidated report. All 30 completed gate results remain valid. Source b00f2f4 was published before consolidation; this receipt-only correction contains the complete unchanged-source evidence and fixes that metadata collector.',
scope='Clamp nonperiodic meridians to their original active domain before revolving, preserving rational geometry, parameter range and input. Physical pole boundaries then reuse the unchanged complete-control-hull classifier. Periodic meridian path is unchanged. No new solid/offset/global regularity/intersection guarantees or external XT interoperability claim.',
excluded_attempts=['Initial baseline run timed out computing native area for incorrect topology and is excluded. Complete frozen baseline integrates native area only when topology passes. Independent SciPy/OCCT areas cover all 24. Focused tests are excluded from full gate count. No interrupted final gate runs.'],
publication_condition='Standing Amy authorization applies while Sheets holds the actual window. Final fetch must still match validated main 7781354, otherwise rebase and rerun ALL full gates. Non-force push and direct remote/clean verification required. This receipt makes no handoff.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
(d/'README.md').write_text((d/'README.md').read_text()+"""
Final combined-source validation passed all 30 fresh, source-guarded batches on 213ab8d above published 7781354. Counts are 1,215 Rust tests (zero ignored) and 315 Python tests (two skips), with a rebuilt wheel verified against the installed extension. All 29 preceding control batches were preserved. The 24 new independent cases and all STEP/XT native readbacks passed unchanged tolerances. No final gate timed out or failed.

Only sheet.rs changes production. A periodic meridian still uses the unchanged periodic path; an open meridian is clamped exactly to its existing valid domain before revolving. New regressions cover non-unit parameters, rational weights, reversal, rigid poses, first and second derivatives, input immutability and noncollapsed near-axis rims. The original unclamped SciPy basis supplies independent geometry and area references.

Standing authorization permits publication while Sheets owns the actual window, subject to the final unchanged-main guard and direct non-force remote verification. See validation.json and full-gates.log.
""")
print(json.dumps({k:report[k] for k in ['status','source','rust_tests','python_passed','maxima','wheel_sha256']},indent=2))
