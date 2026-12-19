from pathlib import Path
import fcntl,hashlib,json,subprocess,shutil,zipfile
r=Path('/Users/amyzhou/.codex/worktrees/62b9/openkernel');rel='crates/bench/results/rational-network-families-20261218';d=r/rel
v=json.loads((d/'validation.json').read_text());source=v['source'];base=v['base']
def git(*a):return subprocess.check_output(['git',*a],cwd=r,text=True).strip()
def sha(p):return hashlib.sha256(p.read_bytes()).hexdigest()
with open('/tmp/openkernel-publication-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
 subprocess.run(['git','fetch','origin','main'],cwd=r,check=True)
 assert git('rev-parse','origin/main')==base,'Main moved: rebase and FULL revalidation required'
 assert git('branch','--show-current')=='codex/sheet-modeling' and git('rev-parse','HEAD')==source
 assert git('merge-base',base,source)==base and git('rev-parse',source+'^{tree}')==v['source_tree']
 assert base=='919ca75d3fbfcf0db4714745689d4a2a5366828c'
 release='Sheets owns the next publication turn.'
 assert release in git('show',base+':COORDINATION.md') and release in (r/'COORDINATION.md').read_text()
 assert not json.loads((r/'.referee/SHEETS_PUBLICATION_HOLD.json').read_text())['active']
 assert v['status']=='fully_validated_candidate' and v['publication_authorized'] and not v['publication_hold']
 assert v['native_maxima']['position']<1e-6 and v['native_maxima']['normalized_first_second_jets']<1e-7
 assert v['input_constraint_maxima']['position']<1e-6 and v['input_constraint_maxima']['normalized_first_second_jets']<1e-7
 assert v['rust_tests']==1201 and v['rust_ignored']==0 and v['python_passed']==315 and v['python_skipped']==2
 assert len(v['batches'])==26 and v['all_prior_commands_preserved'] and v['accepted']==24 and v['baseline_accepted']==0
 assert v['baseline_source']=='919ca75d3fbfcf0db4714745689d4a2a5366828c'
 for p,h in {**v['source_production_sha256'],**v['updated_regression_sha256']}.items():assert sha(r/p)==h
 for p,h in json.loads((d/'baseline.json').read_text())['sha256'].items():
  if p==v['fixture_formatting']['path']:
   original=subprocess.check_output(['git','show',v['baseline_freeze_commit']+':'+p],cwd=r)
   assert hashlib.sha256(original).hexdigest()==h==v['fixture_formatting']['baseline_sha256']
   assert b''.join(original.split())==b''.join((r/p).read_bytes().split())
   assert sha(r/p)==v['fixture_formatting']['formatted_sha256']
  else:assert sha(r/p)==h
 assert sha(d/'referee.py')==v['referee_sha256'] and sha(d/'full-gates.log')==v['full_gates_sha256']
 for p,h in v['exchange_artifact_sha256'].items():assert sha(r/'.referee/rational-network-families'/p)==h
 wheel=Path('/tmp/openkernel-sheets-wheels')/v['wheel'];assert sha(wheel)==v['wheel_sha256']
 installed=subprocess.check_output(['/tmp/openkernel-sheets-venv/bin/python','-c','import openkernel._native as n,hashlib;print(hashlib.sha256(open(n.__file__,"rb").read()).hexdigest())'],text=True).strip()
 with zipfile.ZipFile(wheel) as z:
  names=[n for n in z.namelist() if n.endswith('.so')];assert len(names)==1;assert hashlib.sha256(z.read(names[0])).hexdigest()==installed==v['installed_native_sha256']
 m=json.loads((d/'batch-manifest.json').read_text());assert m['source']==source and m['base']==base and m['batches']==v['batches']
 assert (d/'batch-run.log').read_text().strip().endswith('ALL_BATCHES_PASS')
 for part in v['batches']:assert 'NETWORK_FAMILIES_'+part.upper()+'_PASS' in (d/'full-gates.log').read_text() and source in (d/(part+'-gates.sh')).read_text()
 refs=json.loads((d/'referee.json').read_text());assert len(refs)==24 and all(x['valid'] for x in refs)
 for row in refs:
  for key,limit in [('max_position_error',1e-6),('normalized_jet_error',1e-7),('normalized_seam_error',1e-7),('relative_area_error',1e-7),('native_relative_area_error',1e-7),('quadrature_relative_delta',1e-9),('occt_quadrature_relative_delta',1e-9)]:assert row[key]<limit
 assert v['disk']['minimum_free_bytes']>20*1024**3 and shutil.disk_usage(r).free>20*1024**3
 assert git('rev-parse','codex/parked-constant-jet-blends-7427e3b')=='7427e3b0f1b85fa45ac63f06efc04aa032742784'
 for line in subprocess.check_output(['git','status','--porcelain'],cwd=r,text=True).splitlines():
  path=line[3:];assert path=='COORDINATION.md' or path.startswith(rel+'/'),line
 subprocess.run(['git','diff','--check'],cwd=r,check=True)
 paths=['COORDINATION.md',rel]
 subprocess.run(['git','add','--',*paths],cwd=r,check=True)
 subprocess.run(['git','commit','-m','Record two-family rational network validation','--',*paths],cwd=r,check=True)
 assert not git('status','--porcelain')
 assert not git('diff',source,'HEAD','--','crates/model','crates/geom','crates/bench/examples','python','Cargo.toml','Cargo.lock')
 assert all(p=='COORDINATION.md' or p.startswith(rel+'/') for p in git('diff','--name-only',source,'HEAD').splitlines())
 subprocess.run(['git','fetch','origin','main'],cwd=r,check=True)
 assert git('rev-parse','origin/main')==base,'Main moved after receipt commit: rebase and FULL revalidation required'
 assert shutil.disk_usage(r).free>20*1024**3
 commit=git('rev-parse','HEAD')
 subprocess.run(['git','push','origin','HEAD:refs/heads/main'],cwd=r,check=True)
 assert git('ls-remote','origin','refs/heads/main').split()[0]==commit and not git('status','--porcelain')
 print('PUSHED_MAIN_REMOTE_VERIFIED',commit)
