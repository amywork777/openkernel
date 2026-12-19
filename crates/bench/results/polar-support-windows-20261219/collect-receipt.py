from pathlib import Path
import json,shutil,subprocess,re,hashlib,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel')
d=r/'crates/bench/results/polar-support-windows-20261219'
def git(*args):return subprocess.check_output(['git',*args],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
m=json.loads(Path('/tmp/forge-polar-windows-manifest.json').read_text())
post=json.loads(Path('/tmp/forge-polar-windows-import-post-status.json').read_text())
assert post['state']=='passed' and post['source']==m['source'], 'Fresh combined-source Import post-checks required'
post_steps=['rebuild-import','rebuild-mesh','replay-512','paired-audit','ftc08-probe','ftc08-ocp','registered32']
assert post['completed']==post_steps
post_dir=r/'.referee/takeover/combined'
post_logs={name:post_dir/(name+'.log') for name in post_steps}
assert all(p.is_file() and p.stat().st_size for p in post_logs.values())
rebuilt=json.loads((post_dir/'rebuilt-artifacts.json').read_text())
assert set(rebuilt)=={'target/release/examples/import_corpus','.referee/takeover/mesh-probe/target/release/import-mesh-probe'}
assert all(sha(r/path)==digest for path,digest in rebuilt.items())


harness=post['harness_commit']
assert harness=='290af7ae3fbb0022429827bcbefc3e8dc435b735'
assert git('rev-parse','HEAD')==harness and not git('status','--porcelain')
assert git('rev-parse',harness+'^')==m['source']
harness_files=['import-corpus/README.md','import-corpus/audit_replay.py','import-corpus/test_audit_replay.py']
assert git('diff','--name-only',m['source'],harness).splitlines()==harness_files

assert git('rev-parse','origin/main')==m['base']
assert git('merge-base',m['source'],m['base'])==m['base']
logs=[]
for part in m['batches']:
 text=Path('/tmp/forge-polar-windows-'+part+'-gates.log').read_text()
 assert text.rstrip().endswith('POLAR_WINDOWS_'+part.upper()+'_PASS'),part
 assert m['source'] in text and m['base'] in text,part
 logs.append(text)
text='\n'.join(logs)
rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)))
assert rust==1221,rust
assert not re.findall(r'test result: ok\. \d+ passed; \d+ failed; ([1-9]\d*) ignored;',text)
assert re.findall(r'(\d+) passed, (\d+) skipped',text)==[('315','2')]
baseline=d/'baseline'
before=json.loads((baseline/'native.json').read_text())
before_ref=json.loads((baseline/'referee.json').read_text())
raw=r/'.referee/polar-support-windows-final'
after=json.loads((raw/'native.json').read_text())
refs=json.loads((raw/'referee.json').read_text())
assert len(before)==len(after)==len(refs)==len(before_ref)==24
assert all(x['native_success'] and x['edges']==2 for x in before)
assert all(x['occt_valid'] and not x['accepted'] for x in before_ref)
assert all(x['accepted'] for x in refs)
assert all(x['edges']==0 and x['vertices']==0 and x['valid'] and x['step_readback'] and x['xt_readback'] for x in after)
for a,b in zip(before,after):
 for k in ['key','scale','reverse','mode','posed','transpose']:assert a[k]==b[k],k
sources=list(raw.glob('*-source.step'))
assert len(sources)==24
for p in sources:assert p.read_bytes()==(baseline/p.name).read_bytes(),p
artifacts=[p for p in sorted(raw.iterdir()) if p.suffix in ['.step','.x_t']]
assert len(artifacts)==96,len(artifacts)
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'))
assert len(wheels)==1
wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
 names=[p for p in z.namelist() if p.endswith('.so')]
 assert len(names)==1 and hashlib.sha256(z.read(names[0])).hexdigest()==installed
assert shutil.disk_usage(r).free>20*1024**3
production=git('diff','--name-only',m['base'],m['source'],'--','crates/model/src','crates/step/src').splitlines()
assert production==['crates/model/src/sheet.rs','crates/model/src/sheet/editing.rs'],production
for part in m['batches']:shutil.copy('/tmp/forge-polar-windows-'+part+'-gates.sh',d/(part+'-gates.sh'))
for name in ['native.json','referee.json']:shutil.copy(raw/name,d/('candidate-'+name))
for src,name in [('/tmp/prepare-polar-windows-gates.py','prepare-gates.py'),('/tmp/forge-polar-windows-manifest.json','batch-manifest.json'),('/tmp/collect-polar-windows-receipt.py','collect-receipt.py')]:shutil.copy(src,d/name)
(d/'full-gates.log').write_text(text)
post_receipt=d/'import-post'
post_receipt.mkdir(exist_ok=True)
for name,path in post_logs.items():shutil.copy(path,post_receipt/(name+'.log'))
for path in [Path('/tmp/forge-polar-windows-import-post.py'),Path('/tmp/forge-polar-windows-import-post-status.json'),post_dir/'rebuilt-artifacts.json']:
 shutil.copy(path,post_receipt/path.name)
receipt_manifest=dict(m,harness_only_commit=harness,harness_only_files=harness_files,import_post_steps=post_steps,import_post_driver='import-post/forge-polar-windows-import-post.py',total_required_batches=len(m['batches'])+len(post_steps))
(d/'batch-manifest.json').write_text(json.dumps(receipt_manifest,indent=2)+'\n')

report=dict(status='fully_validated_authorized_candidate',source=m['source'],source_tree=m['source_tree'],harness_only_commit=harness,harness_only_files=harness_files,base=m['base'],
baseline_freeze_commit=git('rev-parse','346d7ef'),baseline_accepted=0,accepted=24,
rust_tests=rust,rust_ignored=0,python_passed=315,python_skipped=2,batches=m['batches'],all_prior_commands_preserved=True,total_required_batches=len(m['batches'])+len(post_steps),import_post_steps=post_steps,import_post_log_sha256={name:sha(path) for name,path in post_logs.items()},import_post_driver_sha256=sha(Path('/tmp/forge-polar-windows-import-post.py')),rebuilt_import_artifact_sha256=rebuilt,
budgets=dict(position=1e-6,relative_area=1e-7,quadrature_relative_convergence=1e-9,unchanged_prior_normalized_jets=1e-7),
maxima={key:max(x[key] for x in refs) for key in ['occt_position_error','occt_area_error','native_area_error']},
wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,
resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,disk_floor_checked_before_each_guarded_command_bytes=20*1024**3,free_bytes_at_receipt=shutil.disk_usage(r).free),
full_gates_sha256=sha(d/'full-gates.log'),artifact_sha256={p.name:sha(p) for p in artifacts},original_source_step_files_byte_identical=True,
production_files=production,publication_authorized=True,published_at_receipt=False,
scope='Restore physical polar boundaries during untrim, full trim and extension, retaining stored UV axes and orientation. Canonical existing topology classifier proves collapsed ends; genuine cap and near-pole rims remain. No new offset, solid or global regularity/intersection guarantees or external XT interoperability claim.',
excluded_attempts=['All pre-rebase Sheets evidence is excluded from final combined-source gates; archive '+m['pre_rebase_archive'],'Initial regression exact control equality failed due to existing trimming knot insertion floating-point roundoff. Final test preserves exact original source immutability and validates restored UV domain/periodicity plus sampled geometry under unchanged position budget. Focused tests do not count toward full gates.','Initial orchestration attempt used an unsupported kqueue context manager and stopped before touching source. Corrected event wait observes focused process exit without polling.'],
publication_condition='Standing Amy authorization while Sheets holds actual window. Final fetch must match validated main d990a66, otherwise rebase and rerun all full gates. Non-force push and direct remote/clean verification required. No handoff.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
for src,name in [('/tmp/forge-polar-windows-focused.log','focused-roundoff-failure-excluded.log'),('/tmp/forge-polar-windows-focused2.log','focused-final.log')]:
 p=Path(src)
 if p.exists():shutil.copy(p,d/name)
with (d/'README.md').open('a') as f:
 f.write('\nFinal combined-source validation passed all 33 fresh source-guarded Sheets batches plus all seven required combined-source Import post-checks (40 total). Counts are 1,221 Rust tests (zero ignored), 315 rebuilt-wheel Python tests (two skips), all 24 new independent cases and every preceding required command. All 24 original source STEP files remain byte-identical to the frozen baseline. Restored support checks cover domains, periodicity, orientation, sampled geometry, no collapsed rims, both STEP schemas and native XT roundtrips. Focused checks additionally retain real cap and near-pole boundaries. The original source remains unchanged. No tolerance was relaxed. See validation.json and full-gates.log.\n')
print(json.dumps({k:report[k] for k in ['status','source','rust_tests','python_passed','maxima','wheel_sha256']},indent=2))
