from pathlib import Path
import hashlib,json,re,shutil,subprocess,zipfile,shlex,math
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');d=r/'crates/bench/results/rational-network-families-20261218'
def git(*a):return subprocess.check_output(['git',*a],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
def commands(p):
 line=next(s for s in p.read_text().splitlines() if s.startswith('python3 crates/bench/results/practical-surfacing-20261216/gates.py '))
 return [s for s in shlex.split(line)[2:] if not s.startswith('test ') and s!='git rev-parse HEAD']
m=json.loads(Path('/tmp/forge-network-families-manifest.json').read_text());source=m['source'];base=m['base'];baseline=json.loads((d/'baseline.json').read_text())
assert git('rev-parse','HEAD')==source and not git('status','--porcelain')
assert git('rev-parse','origin/main')==base and git('merge-base',base,source)==base
release='Sheets owns the next publication turn.'
assert release in git('show',base+':COORDINATION.md') and release in (r/'COORDINATION.md').read_text()
assert not json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text())['active']
assert Path('/tmp/forge-network-families-batches.log').read_text().strip().endswith('ALL_BATCHES_PASS')
logs=[]
for part in m['batches']:
 p=Path('/tmp/forge-network-families-'+part+'-gates.log');text=p.read_text();assert ('NETWORK_FAMILIES_'+part.upper()+'_PASS') in text and source in text;logs.append(text)
text='\n'.join(logs);rust=sum(map(int,re.findall(r'test result: ok\. (\d+) passed;',text)));ignored=sum(map(int,re.findall(r'test result: ok\. \d+ passed; \d+ failed; (\d+) ignored;',text)));py=re.findall(r'(\d+) passed, (\d+) skipped',text)
assert rust==1201 and ignored==0 and py==[('315','2')],(rust,ignored,py)
covered=sum(m['model_integration_groups'],[]);assert len(covered)==len(set(covered));assert sorted(covered)==sorted(p.stem for p in (r/'crates/model/tests').glob('*.rs'))
assert len(m['batches'])==26
for part in m['batches']:assert 'export RUST_TEST_THREADS=4' in Path('/tmp/forge-network-families-'+part+'-gates.sh').read_text()
old=r/'crates/bench/results/rational-networks-20261218';prior={}
for part in m['batches']:
 if part=='exchange_new':continue
 oldpart='exchange_new' if part=='exchange_networks' else part
 original=old/(oldpart+'-gates.sh');actual=commands(Path('/tmp/forge-network-families-'+part+'-gates.sh'))
 if part=='core3':actual=[s.replace('--test sheet_rational_network_families ','') for s in actual]
 assert actual==commands(original),part
 prior[oldpart]=sha(original)
a=json.loads((d/'baseline-cases.json').read_text());out=r/'.referee/rational-network-families';b=json.loads((out/'cases.json').read_text());refs=json.loads((out/'referee.json').read_text())
assert len(a)==len(b)==len(refs)==24;assert not any(x['accepted'] for x in a);assert all(x['accepted'] for x in b);assert all(x['valid'] for x in refs)
for x,y in zip(a,b):
 for key in ['key','scale','mode','transpose','periodic','variant','guide_parameters','parameters','degree','knots','points','weights','path_degree','path_knots','path_points','path_weights','slope','input_jet_errors']:assert x[key]==y[key]
for row in b:
 assert all(math.isfinite(x) for x in row['native_jet_errors']+row['input_jet_errors'])
 assert row['native_jet_errors'][0]<1e-6 and max(row['native_jet_errors'][1:])/row['scale']<1e-7
 assert row['input_jet_errors'][0]<1e-6 and max(row['input_jet_errors'][1:])/row['scale']<1e-7
for row in refs:
 for key,limit in [('max_position_error',1e-6),('normalized_jet_error',1e-7),('normalized_seam_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9),('occt_quadrature_relative_delta',1e-9)]:assert row[key]<limit
formatting=json.loads((d/'fixture-formatting.json').read_text())
for p,h in baseline['sha256'].items():
 if p==formatting['path']:
  original=subprocess.check_output(['git','show','f894dde:'+p],cwd=r)
  assert hashlib.sha256(original).hexdigest()==h==formatting['baseline_sha256']
  assert b''.join(original.split())==b''.join((r/p).read_bytes().split())
  assert sha(r/p)==formatting['formatted_sha256']
 else:assert sha(r/p)==h,p
for p,h in baseline['existing_regression_sha256'].items():
 assert hashlib.sha256(subprocess.check_output(['git','show','f894dde:'+p],cwd=r)).hexdigest()==h
 assert sha(r/p)!=h,p
for p,h in baseline['production_sha256'].items():assert hashlib.sha256(subprocess.check_output(['git','show',baseline['source']+':'+p],cwd=r)).hexdigest()==h
assert not git('diff',baseline['source'],'f894dde','--','crates/geom/src','crates/model/src')
wheels=list(Path('/tmp/openkernel-sheets-wheels').glob('*.whl'));assert len(wheels)==1;wheel=wheels[0]
installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
with zipfile.ZipFile(wheel) as z:
 native=[n for n in z.namelist() if n.endswith('.so')];assert len(native)==1;assert hashlib.sha256(z.read(native[0])).hexdigest()==installed
disk=json.loads(Path('/tmp/forge-network-families-disk.json').read_text());assert disk['minimum_free_bytes']>20*1024**3
for name in ['cases.json','referee.json']:shutil.copy2(out/name,d/name)
for part in m['batches']:shutil.copy2('/tmp/forge-network-families-'+part+'-gates.sh',d/(part+'-gates.sh'))
for src,name in [('/tmp/run-network-families-batches.py','run-batches.py'),('/tmp/prepare-network-families-gates.py','prepare-gates.py'),('/tmp/forge-network-families-manifest.json','batch-manifest.json'),('/tmp/forge-network-families-batches.log','batch-run.log')]:shutil.copy2(src,d/name)
shutil.copy2(r/'.referee/practical-surfacing/constraints.json',d/'prior-practical-constraints.json');(d/'full-gates.log').write_text(text)
report=dict(status='fully_validated_candidate',source=source,source_tree=git('rev-parse',source+'^{tree}'),base=base,baseline_source=baseline['source'],baseline_freeze_commit=git('rev-parse','f894dde'),baseline_accepted=0,accepted=24,baseline_regressions=dict(compiled=True,passed=1,failed=1),rust_tests=rust,rust_ignored=ignored,python_passed=315,python_skipped=2,batches=m['batches'],model_integration_groups=m['model_integration_groups'],all_prior_commands_preserved=True,prior_batch_template_sha256=prior,wheel=wheel.name,wheel_sha256=sha(wheel),installed_native_sha256=installed,disk=disk,resource_limits=dict(shared_cargo_lock='/tmp/openkernel-cargo-amy.lock',cargo_build_jobs=4,rust_test_threads=4,cargo_incremental=False,strict_disk_floor_bytes=20*1024**3),budgets=dict(position=1e-6,normalized_first_second_jets_and_seams=1e-7,relative_area_volume=1e-7,quadrature_relative_convergence=1e-9),new_volume_budget=None,scope='Open curve networks support two rational families with proportional aligned weights within each family. Exact Gordon numerator products over a positive tensor-product denominator preserve both complete curve families. Existing one-rational-family and polynomial constructions remain. Production adds patches/network.rs, routes both rational families and shares the unchanged crossing-grid calculation in patches.rs; three lofting helpers gain internal visibility only. Degree/multiplicity may increase. Varying denominators within a family, periodic/closed networks, caps/solids, global regularity/intersection certificates, Python API extensions, external XT interoperability and knot conditioning changes remain excluded.',cases_by_topology=dict(open=24,periodic=0),cases_by_parameter_orientation=dict(original=12,transposed=12),fixture_formatting=formatting,maxima={k:max(x[k] for x in refs) for k in ['max_position_error','normalized_jet_error','normalized_seam_error','relative_area_error','native_relative_area_error','quadrature_relative_delta','occt_quadrature_relative_delta']},source_production_sha256={p:sha(r/p) for p in [*baseline['production_sha256'],'crates/model/src/sheet/patches/network.rs']},updated_regression_sha256={p:sha(r/p) for p in baseline['existing_regression_sha256']},fixture_sha256=sha(r/'crates/bench/examples/rational_network_families.rs'),baseline_fixture_sha256=baseline['sha256']['crates/bench/examples/rational_network_families.rs'],referee_sha256=sha(d/'referee.py'),full_gates_sha256=sha(d/'full-gates.log'),exchange_artifact_sha256={p.name:sha(p) for p in sorted(out.iterdir()) if p.suffix in ['.step','.x_t'] or p.name=='cases.json'},publication_authorized=True,publication_hold=False,coordination_release='a8e804650cb44e20fe9f5cac2db2b00c8813c76c',publication_window_owner='Sheets',fetched_origin_main_at_receipt=base,preliminary_validation_excluded='The compiled baseline failures and 13 focused Rust tests plus focused referee runs are excluded from final counts. Only all 26 complete fresh source-guarded batches on the committed candidate source count; earlier milestones and interrupted runs provide no final evidence.',prior_practical_note='All six native constraints and twelve native/OCCT topology controls pass; original OCCT Coons/filling comparator constraint misses remain explicit and are not relabeled as parity.',parked_candidate=dict(branch='codex/parked-constant-jet-blends-7427e3b',commit='7427e3b0f1b85fa45ac63f06efc04aa032742784',diagnosis='crates/bench/results/knot-conditioning-20261218',fixed_by_this_milestone=False),before_publication='Actual a8e8046 fillet release verified. Final fetch must match the fully validated combined base; any further main movement requires rebase and ALL full gates again. Non-force main publication only with remote and clean verification.')
report['native_maxima']=dict(position=max(x['native_jet_errors'][0] for x in b),normalized_first_second_jets=max(max(x['native_jet_errors'][1:])/x['scale'] for x in b))
report['input_constraint_maxima']=dict(position=max(x['input_jet_errors'][0] for x in b),normalized_first_second_jets=max(max(x['input_jet_errors'][1:])/x['scale'] for x in b))
assert len(report['exchange_artifact_sha256'])==49
report['toolchain_versions']={name:subprocess.check_output(cmd,text=True).strip() for name,cmd in dict(cargo=['/Users/amyzhou/.cargo/bin/cargo','--version'],rustc=['/Users/amyzhou/.cargo/bin/rustc','--version'],maturin=['/tmp/openkernel-sheets-venv/bin/maturin','--version'],wheel_python=['/tmp/openkernel-sheets-venv/bin/python','--version']).items()}
report['referee_versions']=json.loads(subprocess.check_output(['/usr/bin/python3','-c','import json,sys,importlib.metadata as m;print(json.dumps(dict(python=sys.version,numpy=m.version("numpy"),scipy=m.version("scipy"),occt=m.version("cadquery-ocp"))))'],text=True))
sweep_dir=r/'.referee/periodic-sheet-sweeps'
sweep_refs=json.loads((sweep_dir/'referee.json').read_text());assert len(sweep_refs)==24 and all(x['valid'] for x in sweep_refs)
for row in sweep_refs:
 for key,limit in [('max_position_error',1e-6),('normalized_derivative_error',1e-7),('normalized_seam_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9)]:assert row[key]<limit
shutil.copy2(sweep_dir/'referee.json',d/'prior-periodic-sweeps.json')
report['retained_periodic_sweep_supplement']=dict(cases=24,all_valid=True,fixture_sha256=sha(r/'crates/bench/examples/periodic_sheet_sweeps.rs'),referee_sha256=sha(r/'crates/bench/results/periodic-sheet-sweeps-20261217/referee.py'),report_sha256=sha(d/'prior-periodic-sweeps.json'),note='Retained two-command periodic-sweep control executed as one of all 26 complete source-guarded batches. All 25 prior templates and original budgets are preserved.')
(d/'validation.json').write_text(json.dumps(report,indent=2)+'\n');print(json.dumps({k:report[k] for k in ['source','rust_tests','python_passed','python_skipped','wheel_sha256','maxima','disk']},indent=2))
