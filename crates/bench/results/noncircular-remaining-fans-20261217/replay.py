from pathlib import Path
import os,subprocess,fcntl,json,shutil,hashlib,time,re,sys
phase=sys.argv[1];assert phase in ["geometry","imports","publish"]
root=Path('/tmp/openkernel-general-remaining');os.chdir(root)
receipt_source=root/'crates/bench/results/cylindrical-mixed-fans-20261217'
out=root/'.referee/remaining-fans-20261217';out.mkdir(parents=True,exist_ok=True)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def write(p,v):Path(p).write_text(json.dumps(v,indent=2)+'\n')
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open('/tmp/forge-remaining-replay-'+phase+'.log','w',buffering=1) as log:
 fcntl.flock(lock,fcntl.LOCK_EX)
 def run(args,timeout=1200,**kw):
  print('RUN',args,file=log,flush=True)
  return subprocess.run(args,env=kw.pop('env',env),stdout=log,stderr=subprocess.STDOUT,timeout=timeout,check=True,**kw)
 assert 'FULL SOURCE GATES PASSED' in Path('/tmp/forge-remaining-source-gates.log').read_text()
 info=json.loads(Path('/tmp/forge-remaining-validation-base.json').read_text());base=info['base'];candidate=info['candidate']
 assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==candidate
 assert not subprocess.check_output(['git','status','--porcelain'],text=True).strip()
 baseline=Path('/tmp/openkernel-general-baseline-'+base[:8])
 if not baseline.exists():run(['git','worktree','add','--detach',str(baseline),base])
 assert subprocess.check_output(['git','-C',str(baseline),'rev-parse','HEAD'],text=True).strip()==base
 assert shutil.disk_usage('.').free>18*1024**3
 if phase=='geometry':
  template=Path('/tmp/openkernel-general-probe/Cargo.toml').read_text().replace('/tmp/openkernel-general-carriers',str(root))
  def project(name,source,tree):
   p=Path('/tmp')/name;(p/'src').mkdir(parents=True,exist_ok=True)
   (p/'Cargo.toml').write_text(template.replace('name="openkernel-general-probe"',f'name="{name}"').replace(str(root),str(tree)))
   (p/'src/main.rs').write_text(source)
   return p/'Cargo.toml'
  general=Path('/tmp/openkernel-general-probe/src/main.rs').read_text()
  primary=(receipt_source/'primary-probe.rs').read_text()
  imports=(receipt_source/'import-probe.rs').read_text()
  # Separate baseline target avoids same-version cross-worktree cache contamination.
  base_env=dict(env,CARGO_TARGET_DIR=str(root/'.referee'/('target-general-baseline-'+base[:8])))
  projects=[('general',project('ok-next-frozen',general,root),env),('primary',project('ok-next-primary',primary,root),env),('import',project('ok-next-import',imports,root),env),('baseline-general',project('ok-next-baseline-general',general,baseline),base_env),('baseline-import',project('ok-next-baseline-import',imports,baseline),base_env)]
  binaries={}
  for key,manifest,build_env in projects:
   run(['cargo','build','--release','--offline','--manifest-path',str(manifest)],env=build_env)
   name=manifest.parent.name;dest=out/(key+'-frozen');shutil.copy2(Path(build_env['CARGO_TARGET_DIR'])/'release'/name,dest);binaries[key]=dest
   shutil.copy2(manifest,out/(key+'-Cargo.toml'));shutil.copy2(manifest.parent/'src/main.rs',out/(key+'-probe.rs'))
  write(out/'frozen-binaries.json',{k:{'path':str(p),'sha256':sha(p)} for k,p in binaries.items()})
  poses=[(0.1,0),(1.,1),(10.,1)]
  def cases(kinds,ns,modes):return [dict(kind=k,n=n,mode=m,scale=s,pose=p,radius=0.2) for k in kinds for n in ns for m in modes for s,p in poses]
  groups={'existing':cases(['sphere'],[4,5,6],[0,1,2]),'cylindrical-stops':cases(['stops-cylinder'],[4,5,6],[0]),'noncircular':cases(['cylinder','mixed'],[4],[0]),'primary':cases(['sphere'],[5,6],[0]),'prior-high-valence':cases(['mixed'],[5],[0])+cases(['cylinder'],[6],[0]),'extended':cases(['cylinder'],[5],[0])+cases(['mixed'],[6],[0])}
  plan={'scope':'Development fixtures and independent STEP readback, not independently constructed reference-fillet parity. Six new remaining high-valence cases, cylinder five-way and mixed six-way across three scale/poses, not arbitrary supports or general fan parity.','deadline_seconds':180,'groups':groups};write(out/'plan.json',plan)
  def probe(key,rows,require):
   results=[]
   for c in rows:
    t=time.monotonic();args=[str(binaries[key]),c['kind'],str(c['mode']),str(c['n']),str(c['scale']),str(c['pose']),str(c['radius'])]
    p=subprocess.run(args,env=env,capture_output=True,text=True,timeout=180)
    status='pass' if p.returncode==0 and 'STEP faults []' in p.stdout else 'rejected'
    r=dict(c,status=status,returncode=p.returncode,stdout=p.stdout,stderr=p.stderr,seconds=time.monotonic()-t);results.append(r)
    write(out/(key+'-results.json'),{'binary_sha256':sha(binaries[key]),'plan_sha256':sha(out/'plan.json'),'rows':results})
    print(key,c,status,file=log,flush=True)
    if require:assert status=='pass',r
   return results
  all_cases=groups['existing']+groups['cylindrical-stops']+groups['noncircular']+groups['prior-high-valence']+groups['extended']
  accepted=probe('general',all_cases,True)
  primary_rows=probe('primary',groups['primary'],True)
  # Freeze every successful XT/STEP before another probe can overwrite the exports.
  export=out/'exchange';export.mkdir(exist_ok=True)
  for key,rows in [('general',accepted),('primary',primary_rows)]:
   src=Path('.referee/mixed-fan-primary/exchange' if key=='primary' else '.referee/mixed-carriers/exchange')
   for c in rows:
    stem=f"{c['kind']}-{c['n']}-{c['mode']}-{str(c['scale']).removesuffix('.0')}-{c['pose']}-{c['radius']}"
    for ext in ['step','xt']:
     dest=export/f'{key}-{stem}.{ext}';shutil.copy2(src/f'{stem}.{ext}',dest)
    c['step']=str(export/f'{key}-{stem}.step');c['xt']=str(export/f'{key}-{stem}.xt')
  write(out/'accepted-exchange.json',{'rows':accepted+primary_rows})
  baseline_rows=probe('baseline-general',groups['extended'],False)
  assert all(r['status']!='pass' for r in baseline_rows), 'Unexpected baseline acceptance, investigate before claiming improvement'
  # Run OCCT in a separate interpreter, preserving the independently produced report.
  occt='''from pathlib import Path
 import json,re,hashlib,sys
 from OCP.STEPControl import STEPControl_Reader
 from OCP.IFSelect import IFSelect_RetDone
 from OCP.Interface import Interface_Static
 from OCP.BRepCheck import BRepCheck_Analyzer
 from OCP.GProp import GProp_GProps
 from OCP.TopExp import TopExp_Explorer
 from OCP.TopAbs import TopAbs_SOLID
 from OCP.BRepGProp import BRepGProp
 root=Path(sys.argv[1]);rows=[]
 for c in json.loads((root/'accepted-exchange.json').read_text())['rows']:
  p=Path(c['step']);reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M')
  assert reader.ReadFile(str(p))==IFSelect_RetDone and reader.TransferRoots()>0
  s=reader.OneShape();it=TopExp_Explorer(s,TopAbs_SOLID);count=0
  while it.More():count+=1;it.Next()
  props=GProp_GProps();BRepGProp.VolumeProperties_s(s,props,Eps=1e-12)
  expected=float(re.search(r'^V ([^ ]+)',c['stdout'],re.M)[1]);v=props.Mass()
  row={k:c[k] for k in ['kind','n','mode','scale','pose','radius']}
  row.update(file=p.name,sha256=hashlib.sha256(p.read_bytes()).hexdigest(),xt_sha256=hashlib.sha256(Path(c['xt']).read_bytes()).hexdigest(),valid=BRepCheck_Analyzer(s).IsValid(),solids=count,native_volume=expected,occt_volume=v,relative_difference=abs(v-expected)/expected)
  rows.append(row);(root/'occt-readback.json').write_text(json.dumps({'scope':'STEP readback, not reference-fillet parity','rows':rows},indent=2)+'\\n')
  print(row,flush=True)
  assert row['valid'] and count==1 and row['relative_difference']<1e-8,row
 assert len(rows)==60
 '''
  (out/'check-occt.py').write_text(occt.replace('\n ', '\n'));run(['python3',str(out/'check-occt.py'),str(out)])
 if phase=='imports':
  frozen=json.loads((out/'frozen-binaries.json').read_text());binaries={k:Path(v['path']) for k,v in frozen.items()}
  assert all(sha(binaries[k])==v['sha256'] for k,v in frozen.items())
  for key in ['import','baseline-import']:
   d=out/key;d.mkdir(exist_ok=True);shutil.copy2(binaries[key],d/'frozen-01');shutil.copy2(receipt_source/'import-plan.json',d/'plan.json');shutil.copy2(receipt_source/'import-run.py',d/'run.py');run(['python3',str(d/'run.py')])
  def clean(v):
   if isinstance(v,dict):return {k:clean(x) for k,x in v.items() if k not in ['seconds','stdout','stderr']}
   if isinstance(v,list):return [clean(x) for x in v]
   return v
  a=json.loads((out/'import/results.json').read_text())['rows'];b=json.loads((out/'baseline-import/results.json').read_text())['rows']
  assert len(a)==72 and all(r['status']=='pass' for r in a)
  assert clean(a)==clean(b),'Imported Boolean fields changed against fresh baseline'
 if phase=='publish':
  frozen=json.loads((out/'frozen-binaries.json').read_text())
  assert all(sha(v['path'])==v['sha256'] for v in frozen.values())
  general=json.loads((out/'general-results.json').read_text())['rows']
  primary=json.loads((out/'primary-results.json').read_text())['rows']
  rejected=json.loads((out/'baseline-general-results.json').read_text())['rows']
  assert len(general)==54 and len(primary)==6 and all(r['status']=='pass' for r in general+primary)
  assert len(rejected)==6 and all(r['status']=='rejected' and r['returncode']==0 for r in rejected)
  exchange=json.loads((out/'accepted-exchange.json').read_text())['rows']
  occt=json.loads((out/'occt-readback.json').read_text())['rows']
  assert len(exchange)==60 and len(occt)==60
  exports={Path(c['step']).name:c for c in exchange}
  for row in occt:
   assert row['valid'] and row['solids']==1 and row['relative_difference']<1e-8
   c=exports[row['file']]
   assert sha(c['step'])==row['sha256'] and sha(c['xt'])==row['xt_sha256']
  def clean(v):
   if isinstance(v,dict):return {k:clean(x) for k,x in v.items() if k not in ['seconds','stdout','stderr']}
   if isinstance(v,list):return [clean(x) for x in v]
   return v
  a=json.loads((out/'import/results.json').read_text())['rows'];b=json.loads((out/'baseline-import/results.json').read_text())['rows']
  assert len(a)==len(b)==72 and all(r['status']=='pass' for r in a+b) and clean(a)==clean(b)
  gates=Path('/tmp/forge-remaining-source-gates.log').read_text();workspace=gates.split("RUN ['cargo', 'test', '--release', '--locked', '--workspace', '--all-features']",1)[1]
  count=sum(map(int,re.findall(r'test result: ok\. (\d+) passed',workspace)))
  validation=dict(source_commit=candidate,comparison_base=base,workspace_tests_passed=count,existing_native_and_occt=27,cylindrical_stop_native_and_occt=9,prior_noncircular_four_way_native_and_occt=6,prior_high_valence_native_and_occt=6,new_high_valence_native_and_occt=6,new_baseline_accepted=0,primary_native_and_occt=6,imported_booleans=72,imported_fields_exact=True,scope='Cylinder five-way and mixed six-way fixture families across three scale/poses, retaining prior mixed-five/cylinder-six controls. Not arbitrary-support or independent reference-fillet parity.')
  write(out/'validation.json',validation)
  # Publication guard before writing tracked receipt, with normal non-force push guard again below.
  run(['git','fetch','origin']);assert subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip()==base,'UPSTREAM ADVANCED: rebase and rerun gates/replay before publication'
  receipt=root/'crates/bench/results/noncircular-remaining-fans-20261217';receipt.mkdir(exist_ok=True)
  for name in ['frozen-binaries.json','plan.json','general-results.json','primary-results.json','baseline-general-results.json','occt-readback.json','validation.json','general-probe.rs','primary-probe.rs','import-probe.rs','general-Cargo.toml','primary-Cargo.toml','import-Cargo.toml','baseline-general-Cargo.toml','baseline-import-Cargo.toml','check-occt.py']:shutil.copy2(out/name,receipt/name)
  for key in ['import','baseline-import']:
   for name in ['plan.json','results.json','run.py']:shutil.copy2(out/key/name,receipt/(key+'-'+name))
  shutil.copy2('/tmp/forge-remaining-source-gates.log',receipt/'gates.log');shutil.copy2('/tmp/forge-remaining-source-gates.py',receipt/'gates.py');shutil.copy2('/tmp/forge-remaining-replay.py',receipt/'replay.py')
  (receipt/'source.patch').write_bytes(subprocess.check_output(['git','diff',base,candidate,'--','crates']))
  (receipt/'README.md').write_text(f'''# Noncircular high-valence continuation

 Source `{candidate}` on `{base}`. Full fmt, strict default/all-feature workspace Clippy, all-feature release tests ({count}) and build passed.

 Six new cases, all-cylinder five-way and alternating sphere/cylinder six-way fans at three scale/poses, pass native topology, closed tessellation, sampled G1 contacts, exact XT round-trip and native STEP plus independent OCCT valid single-solid readback. Baseline accepts zero of six. Previous 27 mixed networks, nine cylindrical-stop networks, six noncircular four-way networks, six prior mixed-five/cylinder-six networks and six primary controls remain green. Imported Boolean controls 72/72 match all untimed input/result fields against a fresh baseline exactly.

 Existing source edges and new cap connectors now have distinct continuation bounds. Source-edge guides are bounded by their measured source arc plus endpoint displacements, with length-scaled station density and a hard work budget. New connectors retain the short local bound. Acute corners beyond the old displacement cutoff must follow a signed radius-continuation path with bounded Newton steps, fixed Jacobian orientation and original residual tolerances; a distant direct root alone is not accepted. Arbitrary input NURBS remain excluded. No geometry tolerance relaxation or exporter bypass.

 This is bounded fixture evidence, not general arbitrary support solving or independent reference-fillet parity. Evidence is limited to the listed fixtures; it is not arbitrary-support solving, certified global intersection isolation or independent reference-fillet equivalence.
 ''')
  with open(root/'COORDINATION.md','a') as f:f.write(f'\n\nForge Dec17 noncircular high-valence milestone, source {candidate} on {base}. Six new cylinder-five/mixed-six fixtures pass all native/XT/STEP/OCCT controls versus zero baseline; 54 prior controls remain green. Imported Booleans72/72 exact fresh baseline. Full source gates ({count} tests). Receipt crates/bench/results/noncircular-remaining-fans-20261217. NOT arbitrary supports or independent reference parity.\n')
  run(['git','add','--',str(receipt.relative_to(root)),'COORDINATION.md']);run(['git','commit','-m','Record remaining noncircular fan gates and independent STEP readback','--',str(receipt.relative_to(root)),'COORDINATION.md'])
  assert not subprocess.check_output(['git','status','--porcelain'],text=True).strip()
  run(['git','fetch','origin']);assert subprocess.check_output(['git','rev-parse','origin/main'],text=True).strip()==base,'UPSTREAM ADVANCED before push'
  run(['git','push','origin','HEAD:main'])
  published=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip();remote=subprocess.check_output(['git','ls-remote','origin','refs/heads/main'],text=True).split()[0];assert remote==published
  write(out/'publication.json',dict(commit=published,remote=remote,validation=validation))
  print('PUBLISHED VERIFIED',published,json.dumps(validation),file=log,flush=True)
print(Path('/tmp/forge-remaining-replay-'+phase+'.log').read_text()[-14000:])
