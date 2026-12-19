from pathlib import Path
import json,shutil,subprocess,re,hashlib,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
d=r/'crates/bench/results/transposed-polar-imports-20261219'
def git(*args):return subprocess.check_output(['git',*args],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
m=json.loads(Path('/tmp/forge-transposed-polar-manifest.json').read_text())
assert git('rev-parse','HEAD')==m['source'] and not git('status','--porcelain')
assert git('rev-parse','origin/main')==m['base']
assert git('merge-base',m['source'],m['base'])==m['base']
logs=[]
for part in m['batches']:
    text=Path('/tmp/forge-transposed-polar-'+part+'-gates.log').read_text()
    assert text.rstrip().endswith('TRANSPOSED_POLAR_'+part.upper()+'_PASS'),part
    assert m['source'] in text and m['base'] in text,part
    logs.append(text)
text='\n'.join(logs)
rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)))
assert rust==1217,rust
assert not re.findall(r'test result: ok\. \d+ passed; \d+ failed; ([1-9]\d*) ignored;',text)
assert re.findall(r'(\d+) passed, (\d+) skipped',text)==[('315','2')]
baseline=d/'baseline-d6cbafa'
before=json.loads((baseline/'native.json').read_text())
before_ref=json.loads((baseline/'referee.json').read_text())
raw=r/'.referee/transposed-polar-imports-final'
after=json.loads((raw/'native.json').read_text())
refs=json.loads((raw/'referee.json').read_text())
assert len(before)==len(after)==len(refs)==len(before_ref)==24
assert all(x['valid'] and x['xt_readback'] and not x['step_readback'] for x in before)
assert all(x['native_geometry_accepted'] and x['occt_valid'] and not x['accepted'] for x in before_ref)
assert all(x['accepted'] for x in refs)
assert all(x['step_readback'] and x['xt_readback'] for x in after)
for a,b in zip(before,after):
    for k in ['key','scale','reverse','mode','posed']:assert a[k]==b[k],k
# STEP and XT inputs are byte-identical before and after the reader-only fix.
artifacts=[p for p in sorted(raw.iterdir()) if p.suffix in ['.step','.x_t']]
assert len(artifacts)==48
for p in artifacts:assert p.read_bytes()==(baseline/p.name).read_bytes(),p
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'))
assert len(wheels)==1
wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
    names=[p for p in z.namelist() if p.endswith('.so')]
    assert len(names)==1 and hashlib.sha256(z.read(names[0])).hexdigest()==installed
assert shutil.disk_usage(r).free>20*1024**3
for part in m['batches']:
    shutil.copy('/tmp/forge-transposed-polar-'+part+'-gates.sh',d/(part+'-gates.sh'))
for name in ['native.json','referee.json']:shutil.copy(raw/name,d/('candidate-'+name))
shutil.copy('/tmp/prepare-transposed-polar-gates.py',d/'prepare-gates.py')
shutil.copy('/tmp/forge-transposed-polar-manifest.json',d/'batch-manifest.json')
shutil.copy('/tmp/collect-transposed-polar-receipt.py',d/'collect-receipt.py')
(d/'full-gates.log').write_text(text)
production=git('diff','--name-only',m['base'],m['source'],'--','crates/model/src','crates/step/src').splitlines()
assert production==['crates/step/src/read.rs'],production
report=dict(status='fully_validated_authorized_candidate',source=m['source'],source_tree=m['source_tree'],base=m['base'],
baseline_freeze_commit=git('rev-parse','77f46c2'),baseline_accepted=0,accepted=24,
rust_tests=rust,rust_ignored=0,python_passed=315,python_skipped=2,batches=m['batches'],all_prior_commands_preserved=True,
budgets=dict(position=1e-6,relative_area=1e-7,quadrature_relative_convergence=1e-9,unchanged_prior_normalized_jets=1e-7),
maxima={key:max(x[key] for x in refs) for key in ['occt_position_error','occt_area_error','native_area_error']},
wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,
resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,
disk_floor_checked_before_each_guarded_command_bytes=20*1024**3,free_bytes_at_receipt=shutil.disk_usage(r).free),
full_gates_sha256=sha(d/'full-gates.log'),artifact_sha256={p.name:sha(p) for p in artifacts},baseline_candidate_exchange_files_byte_identical=True,
production_files=production,publication_authorized=True,published_at_receipt=False,
scope='Decode whole-support point bounds for either periodic spline direction only after the existing canonical polar chart proves two collapsed boundaries. Stored supports, parameters, orientation and UV coordinates remain unchanged. No solid/offset/global regularity/intersection guarantees or external XT interoperability claim.',
excluded_attempts=['Focused red test confirms Invalid47 before the fix. An intermediate periodicity-only edit still failed because raw outlines do not canonicalize U-poles; it is excluded. Final source uses existing face_chart_from classification. Focused tests are excluded from the full count.'],
publication_condition='Standing Amy authorization while Sheets holds the actual window. Final fetch must match validated main d6cbafa, otherwise rebase and rerun all full gates. Non-force push and direct remote/clean verification required. No handoff.')
for attempt in sorted(Path('/tmp').glob('forge-transposed-polar-*-gates.log.excluded-*')):
    shutil.copy(attempt,d/attempt.name)
    report['excluded_attempts'].append('Excluded incomplete shell attempt '+attempt.name+'; its entire batch was rerun. Completed identical-source batches were retained.')
old_attempt=Path('/tmp/forge-transposed-polar-core3-timeout-excluded.log')
if old_attempt.exists():
    shutil.copy(old_attempt,d/'core3-timeout-excluded.log')
    report['excluded_attempts'].append('Initial combined shell runner timed out before core3 acquired the shared Cargo lock. The entire core3 batch was rerun; detached execution thereafter has no shell timeout.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
with (d/'README.md').open('a') as f:
    f.write('\nFinal combined-source validation passed all 31 fresh source-guarded batches. Counts are 1,217 Rust tests (zero ignored), 315 rebuilt-wheel Python tests (two skips), all 24 new independent cases and every preceding required command. Native STEP/XT readbacks pass. All 48 STEP/XT input files are byte-identical to the frozen baseline. Stored supports and UV coordinates are not rewritten. Both AP214 and AP242 chart directions, reversals, rigid poses, non-unit meridian parameters and open/singly-capped band rejection have dedicated regressions. See validation.json and full-gates.log.\n')
print(json.dumps({k:report[k] for k in ['status','source','rust_tests','python_passed','maxima','wheel_sha256']},indent=2))
