import os,sys,json,hashlib,subprocess,fcntl,shutil,time,re,collections
from pathlib import Path
root=Path(__file__).resolve().parents[4];os.chdir(root);receipt=root/'crates/bench/results/randomized-fan-holdout-20261217';out=root/'.referee/randomized-fan-holdout-20261217';out.mkdir(parents=True,exist_ok=True)
phase=sys.argv[1];start=int(sys.argv[2]) if len(sys.argv)>2 else 0;stop=int(sys.argv[3]) if len(sys.argv)>3 else 6
plan=json.loads((receipt/'plan.json').read_text());assert hashlib.sha256((receipt/'plan.json').read_bytes()).hexdigest()==(receipt/'plan.sha256').read_text().split()[0]
env=dict(os.environ,CARGO_TARGET_DIR=os.environ.get('CARGO_TARGET_DIR',str(root/'.referee/target-randomized-holdout')),CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
with open('/tmp/openkernel-cargo-amy.lock','a') as lock,open(f'/tmp/forge-holdout-{phase}-{start}.log','w',buffering=1) as log:
 fcntl.flock(lock,fcntl.LOCK_EX)
 binary=out/'baseline-frozen'
 if phase=='build':
  subprocess.run(['cargo','build','--release','--offline','--manifest-path',str(receipt/'Cargo.toml')],env=env,stdout=log,stderr=subprocess.STDOUT,timeout=240,check=True)
  shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-holdout-probe',binary)
  (out/'baseline-binary.json').write_text(json.dumps(dict(commit=subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),sha256=hashlib.sha256(binary.read_bytes()).hexdigest(),plan_sha256=hashlib.sha256((receipt/'plan.json').read_bytes()).hexdigest()),indent=2))
 else:
  assert phase=='discovery'
  frozen=json.loads((out/'baseline-binary.json').read_text());assert hashlib.sha256(binary.read_bytes()).hexdigest()==frozen['sha256']
  resultfile=out/'baseline-discovery.json';results=json.loads(resultfile.read_text()) if resultfile.exists() else dict(binary=frozen,rows=[])
  for c in plan['discovery'][start:stop]:
   assert c['id'] not in [r['id'] for r in results['rows']]
   nums=[c['n'],c['mode'],c['radius']]+c['origin']+c['axis']
   for s in c['supports']:nums += [s['kind']]+s['normal']+s['tangent']+[s['radius'],s['slope']]
   inp=out/(c['id']+'.txt');inp.write_text(' '.join(map(str,nums))+'\n');stem=out/c['id'];began=time.monotonic()
   try:
    p=subprocess.run([str(binary),str(inp),str(stem)],env=env,capture_output=True,text=True,timeout=plan['timeout_seconds']);stdout=p.stdout;stderr=p.stderr;code=p.returncode
    match=re.search(r'^RESULT (\S+)(.*)$',stdout,re.M);status=match[1] if match else 'panic_or_incomplete'
   except subprocess.TimeoutExpired as e:
    stdout=e.stdout or '';stderr=e.stderr or '';stdout=stdout.decode() if isinstance(stdout,bytes) else stdout;stderr=stderr.decode() if isinstance(stderr,bytes) else stderr;code=None;status='blend_timeout' if 'SOURCE_VALID' in stdout else 'source_timeout'
   row=dict(id=c['id'],group=c['group'],n=c['n'],mode=c['mode'],status=status,source_valid='SOURCE_VALID' in stdout,returncode=code,stdout=stdout,stderr=stderr,seconds=time.monotonic()-began)
   if status=='native_exchange_pass':
    try:
     from OCP.STEPControl import STEPControl_Reader
     from OCP.IFSelect import IFSelect_RetDone
     from OCP.Interface import Interface_Static
     from OCP.BRepCheck import BRepCheck_Analyzer
     from OCP.GProp import GProp_GProps
     from OCP.TopExp import TopExp_Explorer
     from OCP.TopAbs import TopAbs_SOLID
     from OCP.BRepGProp import BRepGProp
     reader=STEPControl_Reader();Interface_Static.SetCVal_s('xstep.cascade.unit','M');assert reader.ReadFile(str(stem)+'.step')==IFSelect_RetDone and reader.TransferRoots()>0
     shape=reader.OneShape();it=TopExp_Explorer(shape,TopAbs_SOLID);solids=0
     while it.More():solids+=1;it.Next()
     prop=GProp_GProps();BRepGProp.VolumeProperties_s(shape,prop,Eps=1e-12);v=float(re.search(r'^V ([^ ]+)',stdout,re.M)[1]);relative=abs(v-prop.Mass())/abs(v)
     row['occt']=dict(valid=BRepCheck_Analyzer(shape).IsValid(),solids=solids,relative_volume_error=relative)
     row['status']='pass' if row['occt']['valid'] and solids==1 and relative<1e-8 else 'occt_invalid'
    except Exception as e:row['status']='occt_error';row['occt_error']=repr(e)
   results['rows'].append(row);results['counts']=dict(collections.Counter(r['status'] for r in results['rows']));results['source_valid']=sum(r['source_valid'] for r in results['rows']);results['passed']=sum(r['status']=='pass' for r in results['rows'])
   resultfile.write_text(json.dumps(results,indent=2)+'\n');print({k:v for k,v in row.items() if k not in ['stdout','stderr']},file=log,flush=True)
  print('SUMMARY',json.dumps({k:v for k,v in results.items() if k not in ['rows','binary']}),file=log,flush=True)
print(Path(f'/tmp/forge-holdout-{phase}-{start}.log').read_text()[-16000:])
