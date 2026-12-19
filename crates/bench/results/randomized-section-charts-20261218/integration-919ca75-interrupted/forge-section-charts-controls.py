from pathlib import Path
import os,subprocess,fcntl,json,shutil,hashlib,time,re,sys
phase=sys.argv[1]
assert phase in ['geometry','imports','freeze']
root=Path('/tmp/openkernel-fillet-section-charts');os.chdir(root)

def require_disk_headroom(extra_bytes=512*1024**2):
 import shutil
 free=shutil.disk_usage(root).free
 if free <= 20*1024**3 + extra_bytes:
  raise SystemExit(f'DISK FLOOR: {free/1024**3:.3f} GiB free; require strictly more than 20 GiB plus {extra_bytes/1024**2:.1f} MiB launch/copy headroom. Preserve receipts; do not retry until headroom is restored.')

receipt_source=root/'crates/bench/results/cylindrical-mixed-fans-20261217'
out=root/'.referee/projection-controls';out.mkdir(parents=True,exist_ok=True)
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0',RUST_TEST_THREADS='4');env['PATH']=str(Path.home()/'.cargo/bin')+os.pathsep+env['PATH']
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def write(p,v):Path(p).write_text(json.dumps(v,indent=2)+'\n')
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open('/tmp/forge-section-charts-controls-'+phase+'.log','w',buffering=1) as log:
 if phase in ['geometry','freeze']:fcntl.flock(lock,fcntl.LOCK_EX)
 def run(args,timeout=1200,**kw):
  require_disk_headroom()
  print('RUN',args,file=log,flush=True)
  return subprocess.run(args,env=kw.pop('env',env),stdout=log,stderr=subprocess.STDOUT,timeout=timeout,check=True,**kw)
 assert 'FULL SOURCE GATES PASSED' in (root/'.referee/section-charts-validation/source-gates.log').read_text()
 info=json.loads((root/'.referee/section-charts-validation/integration.json').read_text());base=info['base'];candidate=info['candidate']
 assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==candidate
 assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
 baseline=Path('/tmp/openkernel-section-charts-general-baseline-'+base[:8])
 if not baseline.exists():run(['git','worktree','add','--detach',str(baseline),base])
 assert subprocess.check_output(['git','-C',str(baseline),'rev-parse','HEAD'],text=True).strip()==base
 require_disk_headroom()
 if phase in ['geometry','freeze']:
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
  projects=[('general',project('ok-section-charts-frozen',general,root),env),('primary',project('ok-section-charts-primary',primary,root),env),('import',project('ok-section-charts-import',imports,root),env),('baseline-general',project('ok-section-charts-baseline-general',general,baseline),base_env),('baseline-import',project('ok-section-charts-baseline-import',imports,baseline),base_env)]
  buildinfo=out/'build-info.json'
  if buildinfo.exists() and json.loads(buildinfo.read_text())==info:
   frozen=json.loads((out/'frozen-binaries.json').read_text());binaries={k:Path(v['path']) for k,v in frozen.items()}
   assert all(sha(binaries[k])==v['sha256'] for k,v in frozen.items())
  else:
   binaries={}
   for key,manifest,build_env in projects:
    fcntl.flock(lock,fcntl.LOCK_EX)
    assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==candidate
    assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
    run(['cargo','build','--release','--offline','--manifest-path',str(manifest)],env=build_env)
    name=manifest.parent.name;dest=out/(key+'-frozen');shutil.copy2(Path(build_env['CARGO_TARGET_DIR'])/'release'/name,dest);binaries[key]=dest
    shutil.copy2(manifest,out/(key+'-Cargo.toml'));shutil.copy2(manifest.parent/'src/main.rs',out/(key+'-probe.rs'))
    fcntl.flock(lock,fcntl.LOCK_UN)
   write(out/'frozen-binaries.json',{k:{'path':str(p),'sha256':sha(p)} for k,p in binaries.items()})
   write(buildinfo,info)
  if phase=='freeze':
   print('CONTROL_BINARIES_FROZEN',info,flush=True)
   sys.exit(0)
  # Immutable probes and worktree-local export paths no longer need the build lock.
  fcntl.flock(lock,fcntl.LOCK_UN)
  poses=[(0.1,0),(1.,1),(10.,1)]
  def cases(kinds,ns,modes):return [dict(kind=k,n=n,mode=m,scale=s,pose=p,radius=0.2) for k in kinds for n in ns for m in modes for s,p in poses]
  groups={'existing':cases(['sphere'],[4,5,6],[0,1,2]),'cylindrical-stops':cases(['stops-cylinder'],[4,5,6],[0]),'noncircular':cases(['cylinder','mixed'],[4],[0]),'primary':cases(['sphere'],[5,6],[0]),'prior-high-valence':cases(['mixed'],[5],[0])+cases(['cylinder'],[6],[0]),'extended':cases(['cylinder'],[5],[0])+cases(['mixed'],[6],[0])}
  plan={'scope':'Development fixtures and independent STEP readback, not independently constructed reference-fillet parity. Six new remaining high-valence cases, cylinder five-way and mixed six-way across three scale/poses, not arbitrary supports or general fan parity.','deadline_seconds':180,'groups':groups};write(out/'plan.json',plan)
  def probe(key,rows,require):
   resultpath=out/(key+'-results.json')
   previous=json.loads(resultpath.read_text()) if resultpath.exists() else {}
   if previous:
    assert previous['binary_sha256']==sha(binaries[key]) and previous['plan_sha256']==sha(out/'plan.json')
   results=previous.get('rows',[])
   for c in rows:
    found=[r for r in results if all(r.get(k)==v for k,v in c.items())]
    if found:
     assert len(found)==1
     if require:assert found[0]['status']=='pass'
     continue
    t=time.monotonic();args=[str(binaries[key]),c['kind'],str(c['mode']),str(c['n']),str(c['scale']),str(c['pose']),str(c['radius'])]
    require_disk_headroom()
    p=subprocess.run(args,env=env,capture_output=True,text=True,timeout=180)
    require_disk_headroom(0)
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
     dest=export/f'{key}-{stem}.{ext}';source=src/f'{stem}.{ext}'
     require_disk_headroom(source.stat().st_size)
     shutil.copy2(source,dest)
     require_disk_headroom(0)
    c['step']=str(export/f'{key}-{stem}.step');c['xt']=str(export/f'{key}-{stem}.xt')
  write(out/'accepted-exchange.json',{'rows':accepted+primary_rows})
  baseline_rows=probe('baseline-general',groups['extended'],False)
  assert all(r['status']=='pass' for r in baseline_rows), 'Prior milestone baseline should accept these controls'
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
 root=Path(sys.argv[1]);report=root/'occt-readback.json';rows=json.loads(report.read_text())['rows'] if report.exists() else []
 for c in json.loads((root/'accepted-exchange.json').read_text())['rows']:
  p=Path(c['step']);prior=[r for r in rows if r['file']==p.name]
  if prior:
   assert len(prior)==1
   r=prior[0];assert r['sha256']==hashlib.sha256(p.read_bytes()).hexdigest() and r['xt_sha256']==hashlib.sha256(Path(c['xt']).read_bytes()).hexdigest()
   assert r['valid'] and r['solids']==1 and r['relative_difference']<1e-8
   continue
  reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M')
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

print('PRIOR CONTROL REPLAY PASSED',phase)
