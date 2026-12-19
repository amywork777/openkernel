from pathlib import Path
import hashlib,json,math,re,shlex,shutil,subprocess,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');d=r/'crates/bench/results/refined-fill-jets-20261218'
def git(*a):return subprocess.check_output(['git',*a],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def commands(p):
 line=next(s for s in p.read_text().splitlines() if s.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
 return [s for s in shlex.split(line)[2:] if not s.startswith('test ') and s!='git rev-parse HEAD']
m=json.loads(Path('/tmp/forge-refined-fill-manifest.json').read_text());source=m['source'];base=m['base'];baseline=json.loads((d/'baseline.json').read_text())
assert git('rev-parse','HEAD')==source and not git('status','--porcelain')
assert git('rev-parse','origin/main')==base and git('merge-base',base,source)==base
assert 'FILLET owns the next publication turn' in git('show',base+':COORDINATION.md')
hold=json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text());assert hold['active'] and hold['owner']=='Fillet'
assert hold['handoff_commit']=='e1c2a45e8ab50d95c989dcc4106696f6c0fe2559' and m['publication_hold'] and not m['publication_authorized']
assert git('rev-parse','codex/parked-constant-jet-blends-7427e3b')=='7427e3b0f1b85fa45ac63f06efc04aa032742784'
assert Path('/tmp/forge-refined-fill-batches.log').read_text().strip().endswith('ALL_BATCHES_PASS')
logs=[]
for part in m['batches']:
 p=Path('/tmp/forge-refined-fill-'+part+'-gates.log');text=p.read_text();assert ('REFINED_FILL_'+part.upper()+'_PASS') in text and source in text;logs.append(text)
text='\n'.join(logs)
rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)))
ignored=sum(map(int,re.findall(r'test result: ok\. \d+ passed; \d+ failed; (\d+) ignored;',text)))
py=re.findall(r'(\d+) passed, (\d+) skipped',text)
assert rust==1205 and ignored==0 and py==[('315','2')],(rust,ignored,py)
covered=sum(m['model_integration_groups'],[]);assert len(covered)==len(set(covered))
assert sorted(covered)==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
assert len(m['batches'])==28
for part in m['batches']:assert 'export RUST_TEST_THREADS=4' in Path('/tmp/forge-refined-fill-'+part+'-gates.sh').read_text()
old=r/'crates/bench/results/rational-guide-families-20261218';prior={}
for part in m['batches']:
 if part=='exchange_new':continue
 oldpart='exchange_new' if part=='exchange_guide_families' else part
 oldscript=old/(oldpart+'-gates.sh');newscript=Path('/tmp/forge-refined-fill-'+part+'-gates.sh')
 assert commands(oldscript)==[c.replace('--test sheet_refined_fill_jets ','') for c in commands(newscript)],part
 prior[oldpart]=sha(oldscript)
assert len(prior)==27
out=r/'.referee/refined-fill-jets'
before=json.loads((d/'baseline-cases.json').read_text());after=json.loads((out/'cases.json').read_text());refs=json.loads((out/'referee.json').read_text());baseline_refs=json.loads((d/'baseline-analytic.json').read_text())
assert len(before)==len(after)==len(refs)==len(baseline_refs)==24
assert not any(x['accepted'] for x in before) and all(x['accepted'] for x in after)
assert [x['key'] for x in after]==[x['key'] for x in refs]
for a,b in zip(before,after):
 for k in ['key','scale','rational','order','kind','polygon','inputs']:assert a[k]==b[k]
for row in after:
 assert all(math.isfinite(x) for x in row['native_jet_errors'])
 assert row['native_jet_errors'][0]<1e-6 and max(row['native_jet_errors'][1:])/row['scale']<1e-7
 assert len(row['native_areas'])==3 and all(math.isfinite(x) and x>0 for x in row['native_areas'])
for oldref,row,case in zip(baseline_refs,refs,after):
 assert row['valid']
 for key in ['key','input_normalized_error','analytic_area','quadrature_relative_delta']:assert oldref[key]==row[key]
 for key,limit in [('input_normalized_error',1e-7),('max_position_error',1e-6),('normalized_jet_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9),('occt_quadrature_relative_delta',1e-9)]:assert row[key]<limit
 assert max(abs(x/row['analytic_area']-1) for x in case['native_areas'])<1e-7
for p,h in baseline['sha256'].items():assert sha(r/p)==h,p
for p,h in baseline['production_sha256'].items():assert hashlib.sha256(subprocess.check_output(['git','show',baseline['source']+':'+p],cwd=r)).hexdigest()==h
freeze=git('rev-parse','79781ce')
assert not git('diff',baseline['source'],freeze,'--','crates/geom/src','crates/model/src')
assert git('diff','--name-only',baseline['source'],source,'--','crates/geom/src','crates/model/src')=='crates/model/src/sheet/filling.rs'
assert sha(r/'crates/model/src/sheet/rational.rs')==baseline['production_sha256']['crates/model/src/sheet/rational.rs']
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'));assert len(wheels)==1;wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
 native=[n for n in z.namelist() if n.endswith('.so')];assert len(native)==1;assert hashlib.sha256(z.read(native[0])).hexdigest()==installed
disk=json.loads(Path('/tmp/forge-refined-fill-disk.json').read_text());assert disk['minimum_free_bytes']>20*1024**3
assert shutil.disk_usage(r).free>20*1024**3
for name in ['cases.json','referee.json']:shutil.copy2(out/name,d/name)
for part in m['batches']:shutil.copy2('/tmp/forge-refined-fill-'+part+'-gates.sh',d/(part+'-gates.sh'))
for src,name in [('/tmp/run-refined-fill-batches.py','run-batches.py'),('/tmp/prepare-refined-fill-gates.py','prepare-gates.py'),('/tmp/forge-refined-fill-manifest.json','batch-manifest.json'),('/tmp/forge-refined-fill-batches.log','batch-run.log')]:shutil.copy2(src,d/name)
shutil.copy2(r/'.referee/practical-surfacing/constraints.json',d/'prior-practical-constraints.json');(d/'full-gates.log').write_text(text)
metrics=['input_normalized_error','max_position_error','normalized_jet_error','relative_area_error','native_relative_area_error','quadrature_relative_delta','occt_quadrature_relative_delta']
report=dict(
 status='fully_validated_local_held',source=source,source_tree=git('rev-parse',source+'^{tree}'),base=base,
 baseline_source=baseline['source'],baseline_freeze_commit=freeze,baseline_accepted=0,accepted=24,
 baseline_regressions=dict(compiled=True,passed=1,failed=1),rust_tests=rust,rust_ignored=ignored,python_passed=315,python_skipped=2,
 batches=m['batches'],model_integration_groups=m['model_integration_groups'],all_prior_commands_preserved=True,prior_batch_template_sha256=prior,
 wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,disk=disk,
 resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,strict_disk_floor_bytes=20*1024**3),
 budgets=dict(position=1e-6,normalized_first_second_jets=1e-7,relative_area_volume=1e-7,quadrature_relative_convergence=1e-9),new_volume_budget=None,new_periodic_seam_budget=None,
 unchanged_solver_limits=dict(coefficient_residual=1e-8,pivot=1e-11,degree=[2,8]),
 scope='Nonperiodic polynomial B-spline boundary fields satisfying the existing global tensor-polynomial fill constraints, including homogeneous numerator/weight jets via unchanged rational_fill_sheet. Each normalized knot span contributes complete Bernstein identities using the original full-edge inward direction. Only filling.rs changes production. No general piecewise support, Euclidean rational-jet fitting, denominator selection, caps/solids, global certificates, Python API extension or external XT interoperability.',
 cases_by_rationality=dict(polynomial=12,rational_homogeneous=12),cases_by_continuity=dict(C1=12,C2=12),cases_by_polygon_sides={3:8,4:8,5:8},fill_degree=3,
 maxima={k:max(x[k] for x in refs) for k in metrics},native_maxima=dict(position=max(x['native_jet_errors'][0] for x in after),normalized_first_second_jets=max(max(x['native_jet_errors'][1:])/x['scale'] for x in after)),
 source_production_sha256={p:sha(r/p) for p in baseline['production_sha256']},updated_regression_sha256={},frozen_input_sha256=baseline['sha256'],
 fixture_sha256=sha(r/'crates/bench/examples/refined_fill_jets.rs'),protocol_sha256=sha(r/'crates/bench/examples/support/refined_fill_protocol.rs'),referee_sha256=sha(d/'referee.py'),full_gates_sha256=sha(d/'full-gates.log'),
 exchange_artifact_sha256={p.name:sha(p) for p in sorted(out.iterdir()) if p.suffix in ['.step','.x_t'] or p.name=='cases.json'},
 publication_authorized=False,publication_hold=True,publication_window_owner='Fillet',coordination_handoff=hold['handoff_commit'],fetched_origin_main_at_receipt=base,
 preliminary_validation_excluded='Baseline failures, five focused Rust tests and focused referee checks are excluded. Only all 28 complete fresh source-guarded batches on the committed local source count. Earlier milestones and incomplete runs provide no evidence for this candidate.',
 prior_practical_note='All six native constraints and twelve native/OCCT topology controls pass; original OCCT Coons/filling comparator constraint misses remain explicit and are not relabeled as parity.',
 parked_candidate=dict(branch='codex/parked-constant-jet-blends-7427e3b',commit='7427e3b0f1b85fa45ac63f06efc04aa032742784',fixed_by_this_milestone=False),
 before_publication='LOCAL ONLY. All Sheets pushes of any kind remain held under e1c2a45. Fillet must publish or report blocked in actual coordination, and an actual recorded Sheets window release is required for further code publication. Fetch/rebase and ALL full gates again if main moves. Elapsed time is not release.'
)
assert len(report['exchange_artifact_sha256'])==49
report['toolchain_versions']={name:subprocess.check_output(cmd,text=True).strip() for name,cmd in dict(cargo=['/Users/amyzhou/.cargo/bin/cargo','--version'],rustc=['/Users/amyzhou/.cargo/bin/rustc','--version'],maturin=['/tmp/openkernel-sheets-venv/bin/maturin','--version'],wheel_python=['/tmp/openkernel-sheets-venv/bin/python','--version']).items()}
report['referee_versions']=json.loads(subprocess.check_output(['/usr/bin/python3','-c','import json,sys,importlib.metadata as m;print(json.dumps(dict(python=sys.version,numpy=m.version("numpy"),scipy=m.version("scipy"),occt=m.version("cadquery-ocp"))))'],text=True))
sweep_dir=r/'.referee/periodic-sheet-sweeps';sweep_refs=json.loads((sweep_dir/'referee.json').read_text());assert len(sweep_refs)==24 and all(x['valid'] for x in sweep_refs)
for row in sweep_refs:
 for key,limit in [('max_position_error',1e-6),('normalized_derivative_error',1e-7),('normalized_seam_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9)]:assert row[key]<limit
shutil.copy2(sweep_dir/'referee.json',d/'prior-periodic-sweeps.json')
report['retained_periodic_sweep_supplement']=dict(cases=24,all_valid=True,fixture_sha256=sha(r/'crates/bench/examples/periodic_sheet_sweeps.rs'),referee_sha256=sha(r/'crates/bench/results/periodic-sheet-sweeps-20261217/referee.py'),report_sha256=sha(d/'prior-periodic-sweeps.json'),note='Retained two-command periodic-sweep control executed as one of all 28 complete source-guarded batches. All 27 prior templates and budgets are preserved.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n')
print(json.dumps({k:report[k] for k in ['status','source','rust_tests','python_passed','python_skipped','wheel_sha256','maxima','disk','publication_hold']},indent=2))
