from pathlib import Path
import os,subprocess,fcntl,json,shutil,hashlib,time,re
root=Path('/tmp/openkernel-general-carriers');os.chdir(root)
receipt_source=root/'crates/bench/results/cylindrical-mixed-fans-20261217'
out=root/'.referee/general-fans-20261217';out.mkdir(parents=True,exist_ok=True)
env=dict(os.environ,CARGO_TARGET_DIR='/Users/amyzhou/Desktop/Code/openkernel/.referee/target-general-aca7',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def write(p,v):Path(p).write_text(json.dumps(v,indent=2)+'\n')
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open('/tmp/forge-general-replay-resume.log','w',buffering=1) as log:
 fcntl.flock(lock,fcntl.LOCK_EX)
 def run(args,timeout=1200,**kw):
  print('RUN',args,file=log,flush=True)
  return subprocess.run(args,env=kw.pop('env',env),stdout=log,stderr=subprocess.STDOUT,timeout=timeout,check=True,**kw)
 assert 'FULL SOURCE GATES PASSED' in Path('/tmp/forge-general-source-gates.log').read_text()
 info=json.loads(Path('/tmp/forge-general-validation-base.json').read_text());base=info['base'];candidate=info['candidate']
 assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==candidate
 assert not subprocess.check_output(['git','status','--porcelain'],text=True).strip()
 baseline=Path('/tmp/openkernel-general-baseline-'+base[:8])
 if not baseline.exists():run(['git','worktree','add','--detach',str(baseline),base])
 assert subprocess.check_output(['git','-C',str(baseline),'rev-parse','HEAD'],text=True).strip()==base
 assert shutil.disk_usage('.').free>18*1024**3

 # Resume the interrupted control replay without rebuilding or replacing any frozen export.
 assert len(json.loads((out/'occt-readback.json').read_text())['rows'])==48
 assert len(json.loads((out/'general-results.json').read_text())['rows'])==42
 assert len(json.loads((out/'primary-results.json').read_text())['rows'])==6
 assert all(r['status']=='rejected' for r in json.loads((out/'baseline-general-results.json').read_text())['rows'])
 for key in ['import','baseline-import']:
  d=out/key;d.mkdir(exist_ok=True)
  if not (d/'frozen-01').exists():shutil.copy2(out/(key+'-frozen'),d/'frozen-01')
  assert sha(d/'frozen-01')==sha(out/(key+'-frozen'))
  shutil.copy2(receipt_source/'import-plan.json',d/'plan.json');shutil.copy2(receipt_source/'import-run.py',d/'run.py')
  runner=(d/'run.py').read_text()
  needle="(root/'source.patch').write_bytes"
  pos=runner.index(needle)
  runner=runner[:pos]+"""previous=root/'results.json'
if previous.exists():
 old=json.loads(previous.read_text())
 assert all(old[k]==receipt[k] for k in ['plan_sha256','executable_sha256','base_commit'])
 assert all(r['status']=='pass' for r in old['rows'])
 receipt['rows']=old['rows']
done={(r['id'],r['tool'],r['operation']):r for r in receipt['rows']}
"""+runner[pos:]
  needle="   if blocked: row.update(status='input_blocked',reason=blocked)"
  runner=runner.replace(needle,"""   identity=(row['id'],row['tool'],row['operation'])
   if identity in done:
    assert all(done[identity][k]==v for k,v in row.items())
    continue
"""+needle)
  (d/'resume.py').write_text(runner)
  run(['python3',str(d/'resume.py')],cwd=root if key=='import' else baseline,timeout=480)
  result=json.loads((d/'results.json').read_text())
  assert len(result['rows'])==72 and len({(r['id'],r['tool'],r['operation']) for r in result['rows']})==72
 def clean(v):
  if isinstance(v,dict):return {k:clean(x) for k,x in v.items() if k not in ['seconds','stdout','stderr']}
  if isinstance(v,list):return [clean(x) for x in v]
  return v
 a=json.loads((out/'import/results.json').read_text())['rows'];b=json.loads((out/'baseline-import/results.json').read_text())['rows']
 assert len(a)==72 and all(r['status']=='pass' for r in a)
 assert clean(a)==clean(b),'Imported Boolean fields changed against fresh baseline'
 gates=Path('/tmp/forge-general-source-gates.log').read_text();workspace=gates.split("RUN ['cargo', 'test', '--release', '--locked', '--workspace', '--all-features']",1)[1]
 count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',workspace)))
 validation=dict(source_commit=candidate,comparison_base=base,workspace_tests_passed=count,existing_native_and_occt=27,cylindrical_stop_native_and_occt=9,new_noncircular_native_and_occt=6,new_baseline_accepted=0,primary_native_and_occt=6,imported_booleans=72,imported_fields_exact=True,scope='Two noncircular four-way fixture families across three scale/poses. Not arbitrary-support or general five/six-way support; not independent reference-fillet parity.')
 write(out/'validation.json',validation)
 # Publication guard before writing tracked receipt, with normal non-force push guard again below.
 run(['git','fetch','origin']);assert subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip()==base,'UPSTREAM ADVANCED: rebase and rerun gates/replay before publication'
 receipt=root/'crates/bench/results/noncircular-mixed-fans-20261217';receipt.mkdir(exist_ok=True)
 for name in ['plan.json','general-results.json','primary-results.json','baseline-general-results.json','occt-readback.json','validation.json','general-probe.rs','primary-probe.rs','import-probe.rs','general-Cargo.toml','primary-Cargo.toml','import-Cargo.toml','baseline-general-Cargo.toml','baseline-import-Cargo.toml','check-occt.py']:shutil.copy2(out/name,receipt/name)
 for key in ['import','baseline-import']:
  for name in ['plan.json','results.json','run.py']:shutil.copy2(out/key/name,receipt/(key+'-'+name))
 shutil.copy2('/tmp/forge-general-source-gates.log',receipt/'gates.log');shutil.copy2('/tmp/forge-general-source-gates.py',receipt/'gates.py');shutil.copy2('/tmp/forge-general-replay-publish.py',receipt/'replay.py');shutil.copy2('/tmp/forge-general-replay-resume.py',receipt/'resume.py')
 (receipt/'source.patch').write_bytes(subprocess.check_output(['git','diff',base,candidate,'--','crates']))
 (receipt/'README.md').write_text(f'''# Noncircular mixed four-way networks\n\nSource `{candidate}` on `{base}`. Full formatting, strict Clippy default/all-feature, workspace all-feature release tests ({count}) and build passed.\n\nSix new noncircular four-way cases (all-cylinder and alternating sphere/cylinder walls, three scale/poses) pass native topology, closed tessellation, sampled G1 contacts, XT exact round-trip and STEP native/independent OCCT single-solid readback. Fresh baseline accepts zero of six. Existing 27 networks, nine cylindrical-stop cases, six primary strips and 72 imported Boolean cases remain green; imported untimed result/input fields match the freshly rebuilt baseline exactly.\n\nIntersection support acceleration is differentiated analytically. Local monotone quintic chart maps preserve native rail locus while matching geometric jets, and noncircular fits refine until sampled internal normals meet a stricter check than XT requires. Existing analytic-circle radius fitting is unchanged; every replay export still undergoes the unmodified XT checks. No tolerance relaxation or exporter bypass.\n\nScope remains bounded. These are development controls, not holdouts or independent reference-fillet equivalence. General five/six-way noncircular fans and arbitrary support surfaces are not established. See JSON reports and frozen probe sources for exact inputs and measurements.\n''')
 with open(root/'COORDINATION.md','a') as f:f.write(f'\n\n## Forge, Dec 17, noncircular four-way milestone\n\nValidated source {candidate} on {base}: six new noncircular four-way cases versus zero baseline; existing 27 networks, nine cylindrical-stop networks, six primary controls all pass native/OCCT. Imported Booleans 72/72 exact versus fresh baseline. Full fmt/strict Clippy/workspace release gates pass ({count} tests). Receipt crates/bench/results/noncircular-mixed-fans-20261217. Not general arbitrary-support or five/six-way fan parity.\n')
 run(['git','add','--',str(receipt.relative_to(root)),'COORDINATION.md']);run(['git','commit','-m','Record noncircular four-way fan gates and independent STEP readback','--',str(receipt.relative_to(root)),'COORDINATION.md'])
 assert not subprocess.check_output(['git','status','--porcelain'],text=True).strip()
 run(['git','fetch','origin']);assert subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip()==base,'UPSTREAM ADVANCED before push'
 run(['git','push','origin','HEAD:main'])
 published=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();remote=subprocess.check_output(['git','ls-remote','origin','refs/heads/main'],text=True).split()[0];assert remote==published
 write(out/'publication.json',dict(commit=published,remote=remote,validation=validation))
 print('PUBLISHED VERIFIED',published,json.dumps(validation),file=log,flush=True)
print(Path('/tmp/forge-general-replay-resume.log').read_text()[-10000:])
