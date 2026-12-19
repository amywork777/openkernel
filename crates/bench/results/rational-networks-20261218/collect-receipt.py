from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile,shlex
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');d=r/'crates/bench/results/rational-networks-20261218'
def git(*a):return subprocess.check_output(['git',*a],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def commands(p):
 line=next(s for s in p.read_text().splitlines() if s.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
 return [s for s in shlex.split(line)[2:] if not s.startswith('test ') and s!='git rev-parse HEAD']
m=json.loads(Path('/tmp/forge-network-manifest.json').read_text());source=m['source'];base=m['base'];baseline=json.loads((d/'baseline.json').read_text())
assert git('rev-parse','HEAD')==source and not git('status','--porcelain')
assert git('rev-parse','origin/main')==base and git('merge-base',base,source)==base
release='Sheets owns the next publication turn.'
assert release in git('show',base+':COORDINATION.md') and release in (r/'COORDINATION.md').read_text()
assert not json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text())['active']
assert Path('/tmp/forge-network-batches.log').read_text().strip().endswith('ALL_BATCHES_PASS')
logs=[]
for part in m['batches']:
 p=Path('/tmp/forge-network-'+part+'-gates.log');text=p.read_text();assert ('NETWORK_'+part.upper()+'_PASS') in text and source in text;logs.append(text)
text='\n'.join(logs);rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)));ignored=sum(map(int,re.findall(r'test result: ok\. \d+ passed; \d+ failed; (\d+) ignored;',text)));py=re.findall(r'(\d+) passed, (\d+) skipped',text)
assert rust==1199 and ignored==0 and py==[('315','2')],(rust,ignored,py)
covered=sum(m['model_integration_groups'],[]);assert len(covered)==len(set(covered));assert sorted(covered)==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
assert len(m['batches'])==25
for part in m['batches']:assert 'export RUST_TEST_THREADS=4' in Path('/tmp/forge-network-'+part+'-gates.sh').read_text()
old=r/'crates/bench/results/rational-multiple-guides-20261218';prior={}
for part in m['batches']:
 if part=='exchange_new':continue
 oldpart='exchange_new' if part=='exchange_multiple' else part
 original=old/(oldpart+'-gates.sh');actual=commands(Path('/tmp/forge-network-'+part+'-gates.sh'))
 if part=='core3':actual=[s.replace('--test sheet_rational_networks ','') for s in actual]
 assert actual==commands(original),part
 prior[oldpart]=sha(original)
a=json.loads((d/'baseline-cases.json').read_text());out=r/'.referee/rational-networks';b=json.loads((out/'cases.json').read_text());refs=json.loads((out/'referee.json').read_text())
assert len(a)==len(b)==len(refs)==24;assert not any(x['accepted'] for x in a);assert all(x['accepted'] for x in b);assert all(x['valid'] for x in refs)
for x,y in zip(a,b):
 for key in ['key','scale','mode','transpose','periodic','variant','guide_parameters','parameters','degree','knots','points','weights']:assert x[key]==y[key]
for row in refs:
 for key,limit in [('max_position_error',1e-6),('normalized_jet_error',1e-7),('normalized_seam_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9),('occt_quadrature_relative_delta',1e-9)]:assert row[key]<limit
for p,h in baseline['sha256'].items():assert sha(r/p)==h,p
for p,h in baseline['production_sha256'].items():assert hashlib.sha256(subprocess.check_output(['git','show',baseline['source']+':'+p],cwd=r)).hexdigest()==h
assert not git('diff',baseline['source'],'1b23ba2','--','crates/geom/src','crates/model/src')
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'));assert len(wheels)==1;wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
 native=[n for n in z.namelist() if n.endswith('.so')];assert len(native)==1;assert hashlib.sha256(z.read(native[0])).hexdigest()==installed
disk=json.loads(Path('/tmp/forge-network-disk.json').read_text());assert disk['minimum_free_bytes']>20*1024**3
for name in ['cases.json','referee.json']:shutil.copy2(out/name,d/name)
for part in m['batches']:shutil.copy2('/tmp/forge-network-'+part+'-gates.sh',d/(part+'-gates.sh'))
for src,name in [('/tmp/run-network-batches.py','run-batches.py'),('/tmp/prepare-network-gates.py','prepare-gates.py'),('/tmp/forge-network-manifest.json','batch-manifest.json'),('/tmp/forge-network-batches.log','batch-run.log')]:shutil.copy2(src,d/name)
shutil.copy2(r/'.referee/practical-surfacing/constraints.json',d/'prior-practical-constraints.json');(d/'full-gates.log').write_text(text)
report=dict(status='fully_validated_candidate',source=source,source_tree=git('rev-parse',source+'^{tree}'),base=base,baseline_source=baseline['source'],baseline_freeze_commit=git('rev-parse','1b23ba2'),baseline_accepted=0,accepted=24,baseline_regressions=dict(compiled=True,passed=1,failed=1),rust_tests=rust,rust_ignored=ignored,python_passed=315,python_skipped=2,batches=m['batches'],model_integration_groups=m['model_integration_groups'],all_prior_commands_preserved=True,prior_batch_template_sha256=prior,wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,disk=disk,resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,strict_disk_floor_bytes=20*1024**3),budgets=dict(position=1e-6,normalized_first_second_jets_and_seams=1e-7,relative_area_volume=1e-7,quadrature_relative_convergence=1e-9),new_volume_budget=None,scope='Open curve networks support one common-weight rational family and one polynomial family, in either parameter direction. Reuses the exact guided-loft Gordon correction and complete-curve checks; parameter transposition retains rational weights. Degree/multiplicity may increase. Both families rational, periodic/closed networks and varying section denominators remain unsupported. No knot merging, insertion/evaluator change, Hermite prototype, caps/solids, global regularity/intersection certificate, Python API extension or external XT interoperability claim.',cases_by_topology=dict(open=24,periodic=0),cases_by_rational_direction=dict(u=12,v=12),maxima={k:max(x[k] for x in refs) for k in ['max_position_error','normalized_jet_error','normalized_seam_error','relative_area_error','native_relative_area_error','quadrature_relative_delta','occt_quadrature_relative_delta']},source_production_sha256={p:sha(r/p) for p in baseline['production_sha256']},updated_regression_sha256={},fixture_sha256=sha(r/'crates/bench/examples/rational_networks.rs'),baseline_fixture_sha256=baseline['sha256']['crates/bench/examples/rational_networks.rs'],referee_sha256=sha(d/'referee.py'),full_gates_sha256=sha(d/'full-gates.log'),exchange_artifact_sha256={p.name:sha(p) for p in sorted(out.iterdir()) if p.suffix in ['.step','.x_t'] or p.name=='cases.json'},publication_authorized=True,publication_hold=False,coordination_release='a8e804650cb44e20fe9f5cac2db2b00c8813c76c',publication_window_owner='Sheets',fetched_origin_main_at_receipt=base,interrupted_sources=['8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec','095a58fe6aa840e397749054e116ef2ce108241a'],interrupted_receipt='crates/bench/results/rational-networks-20261218/resource-blocker',preliminary_validation_excluded='Both disk-interrupted runs (8a580c0 and 095a58f) are excluded in full. Only complete source-guarded batches on this source count. Prior milestone/focused runs, pre-handoff/interrupted runs, baseline failures and the parked knot diagnosis are excluded.',prior_practical_note='All six native constraints and twelve native/OCCT topology controls pass; original OCCT Coons/filling comparator constraint misses remain explicit and are not relabeled as parity.',parked_candidate=dict(branch='codex/parked-constant-jet-blends-7427e3b',commit='7427e3b0f1b85fa45ac63f06efc04aa032742784',diagnosis='crates/bench/results/knot-conditioning-20261218',fixed_by_this_milestone=False),before_publication='Actual a8e8046 fillet release verified. Final fetch must match the fully validated combined base; any further main movement requires rebase and ALL full gates again. Non-force main publication only with remote and clean verification.')
assert len(report['exchange_artifact_sha256'])==49
report['toolchain_versions']={name:subprocess.check_output(cmd,text=True).strip() for name,cmd in dict(cargo=['/Users/amyzhou/.cargo/bin/cargo','--version'],rustc=['/Users/amyzhou/.cargo/bin/rustc','--version'],maturin=['/tmp/openkernel-sheets-venv/bin/maturin','--version'],wheel_python=['/tmp/openkernel-sheets-venv/bin/python','--version']).items()}
report['referee_versions']=json.loads(subprocess.check_output(['/usr/bin/python3','-c','import json,sys,importlib.metadata as m;print(json.dumps(dict(python=sys.version,numpy=m.version("numpy"),scipy=m.version("scipy"),occt=m.version("cadquery-ocp"))))'],text=True))
sweep_dir=r/'.referee/periodic-sheet-sweeps'
sweep_refs=json.loads((sweep_dir/'referee.json').read_text());assert len(sweep_refs)==24 and all(x['valid'] for x in sweep_refs)
for row in sweep_refs:
 for key,limit in [('max_position_error',1e-6),('normalized_derivative_error',1e-7),('normalized_seam_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9)]:assert row[key]<limit
shutil.copy2(sweep_dir/'referee.json',d/'prior-periodic-sweeps.json')
report['retained_periodic_sweep_supplement']=dict(cases=24,all_valid=True,fixture_sha256=sha(r/'crates/bench/examples/periodic_sheet_sweeps.rs'),referee_sha256=sha(r/'crates/bench/results/periodic-sheet-sweeps-20261217/referee.py'),report_sha256=sha(d/'prior-periodic-sweeps.json'),note='Retained two-command periodic-sweep control executed as one of all 25 complete source-guarded batches. All 24 prior templates and original budgets are preserved.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps({k:report[k] for k in ['source','rust_tests','python_passed','python_skipped','wheel_sha256','maxima','disk']},indent=2))
