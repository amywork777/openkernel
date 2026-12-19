from pathlib import Path
import fcntl,hashlib,json,math,shutil,subprocess,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');rel='crates/bench/results/refined-fill-jets-20261218';d=r/rel
v=json.loads((d/'validation.json').read_text());source=v['source'];base=v['base']
def git(*a):return subprocess.check_output(['git',*a],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
with open('/tmp/openkernel-publication-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
 subprocess.run(['git','fetch','origin','main'],cwd=r,check=True)
 assert git('rev-parse','origin/main')==base,'Main moved: rebase and ALL full validation required'
 assert base=='73031d56c962a1ef56ff4c5bab62285f7fa315d0'
 assert git('branch','--show-current')=='codex/sheet-modeling' and git('rev-parse','HEAD')==source
 assert git('merge-base',base,source)==base and git('rev-parse',source+'^{tree}')==v['source_tree']
 assert git('merge-base','afdd8d3',source)=='afdd8d34386ab069e06217f33445e9715c0d8f7b'
 assert 'FILLET now explicitly releases the next publication turn to SHEETS.' in git('show',base+':COORDINATION.md')
 hold=json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text())
 assert not hold['active'] and hold['owner']=='Sheets' and hold['release_commit']==base
 assert v['status']=='fully_validated_combined_candidate' and v['publication_authorized'] and not v['publication_hold']
 assert v['coordination_release']==base and v['publication_window_owner']=='Sheets'
 assert v['rust_tests']==1208 and v['rust_ignored']==0 and v['python_passed']==315 and v['python_skipped']==2
 assert len(v['batches'])==28 and v['all_prior_commands_preserved'] and v['accepted']==24 and v['baseline_accepted']==0
 assert v['baseline_source']=='e1c2a45e8ab50d95c989dcc4106696f6c0fe2559'
 assert v['unchanged_solver_limits']==dict(coefficient_residual=1e-8,pivot=1e-11,degree=[2,8])
 assert v['native_maxima']['position']<1e-6 and v['native_maxima']['normalized_first_second_jets']<1e-7
 for p,h in {**v['source_production_sha256'],**v['frozen_input_sha256'],**v['inherited_fillet_sha256']}.items():assert sha(r/p)==h,p
 for p,h in v['inherited_fillet_sha256'].items():assert hashlib.sha256(subprocess.check_output(['git','show',base+':'+p],cwd=r)).hexdigest()==h,p
 assert sha(d/'combined-source-freeze.json')==v['combined_source_freeze_sha256']
 assert sha(d/'full-gates.log')==v['full_gates_sha256'] and sha(d/'referee.py')==v['referee_sha256'] and sha(d/'referee.json')==v['referee_result_sha256']
 assert sha(d/'pre-rebase-held/evidence.tar.gz')==v['excluded_held_evidence']['archive_sha256']
 assert sha(d/'pre-rebase-held/manifest.json')==v['excluded_held_evidence']['manifest_sha256'] and not v['excluded_held_evidence']['counts_used_in_final']
 for p,h in v['exchange_artifact_sha256'].items():assert sha(r/'.referee/refined-fill-jets'/p)==h
 assert sha(d/'cases.json')==v['exchange_artifact_sha256']['cases.json'] and len(v['exchange_artifact_sha256'])==49
 refs=json.loads((d/'referee.json').read_text());assert len(refs)==24 and all(x['valid'] for x in refs)
 for row in refs:
  for key,limit in [('input_normalized_error',1e-7),('max_position_error',1e-6),('normalized_jet_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9),('occt_quadrature_relative_delta',1e-9)]:assert math.isfinite(row[key]) and row[key]<limit
 wheel=Path('/tmp/openkernel-sheets-wheels')/v['wheel'];assert sha(wheel)==v['wheel_sha256']
 installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
 with zipfile.ZipFile(wheel) as z:
  natives=[n for n in z.namelist() if n.endswith('.so')];assert len(natives)==1;assert hashlib.sha256(z.read(natives[0])).hexdigest()==installed==v['installed_native_sha256']
 m=json.loads((d/'batch-manifest.json').read_text());assert m['source']==source and m['base']==base and m['batches']==v['batches']
 assert m['inherited_test_targets']==['section_chart_blends'] and not m['publication_hold'] and m['publication_authorized']
 assert (d/'batch-run.log').read_text().strip().endswith('ALL_BATCHES_PASS')
 for part in v['batches']:
  assert 'COMBINED_REFINED_FILL_'+part.upper()+'_PASS' in (d/'full-gates.log').read_text()
  s=(d/(part+'-gates.sh')).read_text();assert source in s and base in s and 'export RUST_TEST_THREADS=4' in s
 assert sha(d/'wheel-witness.json')==v['wheel_witness_sha256']
 witness=json.loads((d/'wheel-witness.json').read_text());assert witness['source']==source and witness['base']==base and witness['wheel_sha256']==v['wheel_sha256'] and witness['installed_native_sha256']==installed
 assert v['disk']['minimum_free_bytes']>20*1024**3 and shutil.disk_usage(r).free>20*1024**3
 assert git('rev-parse','codex/parked-constant-jet-blends-7427e3b')=='7427e3b0f1b85fa45ac63f06efc04aa032742784'
 assert set(git('diff','--name-only').splitlines())=={'COORDINATION.md',rel+'/README.md'}
 for line in subprocess.check_output(['git','status','--porcelain'],cwd=r,text=True).splitlines():
  p=line[3:];assert p=='COORDINATION.md' or p.startswith(rel+'/'),line
 subprocess.run(['git','diff','--check'],cwd=r,check=True)
 paths=['COORDINATION.md',rel]
 subprocess.run(['git','add','--',*paths],cwd=r,check=True)
 subprocess.run(['git','commit','-m','Record fresh combined refined-fill validation','--',*paths],cwd=r,check=True)
 assert not git('status','--porcelain')
 assert not git('diff',source,'HEAD','--','crates/model','crates/geom','crates/bench/examples','python','Cargo.toml','Cargo.lock')
 assert all(p=='COORDINATION.md' or p.startswith(rel+'/') for p in git('diff','--name-only',source,'HEAD').splitlines())
 subprocess.run(['git','fetch','origin','main'],cwd=r,check=True)
 assert git('rev-parse','origin/main')==base,'Main moved after receipt commit: rebase and ALL full validation required'
 assert shutil.disk_usage(r).free>20*1024**3
 commit=git('rev-parse','HEAD')
 subprocess.run(['git','push','origin','HEAD:refs/heads/main'],cwd=r,check=True)
 assert git('ls-remote','origin','refs/heads/main').split()[0]==commit and not git('status','--porcelain')
 print('PUSHED_MAIN_REMOTE_VERIFIED',commit)
 print('AUTHORIZED_SINGLE_MILESTONE_COMPLETE')
