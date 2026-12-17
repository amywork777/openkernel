from pathlib import Path
import subprocess,fcntl,os,json,hashlib,re,time,collections,shutil,sys
root=Path('/tmp/openkernel-fan-holdout');os.chdir(root);receipt=root/'crates/bench/results/randomized-fan-holdout-20261217';out=root/'.referee/randomized-fan-holdout-20261217';phase=sys.argv[1];start=int(sys.argv[2]) if len(sys.argv)>2 else 0;stop=int(sys.argv[3]) if len(sys.argv)>3 else 6
assert phase in ['freeze','discovery','confirmation']
env=dict(os.environ,CARGO_TARGET_DIR='/tmp/openkernel-general-carriers/.referee/target-next-fans',CARGO_BUILD_JOBS='4',CARGO_INCREMENTAL='0');env['PATH']=str(Path.home()/'.cargo/bin')+':'+env['PATH']
def sha(p):return hashlib.sha256(Path(p).read_bytes()).hexdigest()
def save(p,d):Path(p).write_text(json.dumps(d,indent=2)+'\n')
def evaluate(binary,c,prefix):
 nums=[c['n'],c['mode'],c['radius']]+c['origin']+c['axis']
 for s in c['supports']:nums += [s['kind']]+s['normal']+s['tangent']+[s['radius'],s['slope']]
 inp=out/(c['id']+'.txt');inp.write_text(' '.join(map(str,nums))+'\n');stem=out/(prefix+'-'+c['id']);began=time.monotonic()
 try:
  p=subprocess.run([str(binary),str(inp),str(stem)],env=env,capture_output=True,text=True,timeout=90);stdout=p.stdout;stderr=p.stderr;code=p.returncode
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
   row['occt']=dict(valid=BRepCheck_Analyzer(shape).IsValid(),solids=solids,relative_volume_error=relative,step_sha256=sha(str(stem)+'.step'),xt_sha256=sha(str(stem)+'.xt'))
   row['status']='pass' if row['occt']['valid'] and solids==1 and relative<1e-8 else 'occt_invalid'
  except Exception as e:row['status']='occt_error';row['occt_error']=repr(e)
 return row
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 # Only compilation shares Cargo artifacts. Frozen-binary evaluations use
 # unique input/export paths and must not hold up surfacing's Cargo gates.
 if phase=='freeze':fcntl.flock(lock,fcntl.LOCK_EX)
 assert 'FULL SOURCE GATES PASSED' in Path('/tmp/forge-holdout-source-gates.log').read_text(),'post-rebase source gates incomplete'
 info=json.loads(Path('/tmp/forge-holdout-validation-base.json').read_text());assert subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip()==info['candidate'];assert not subprocess.check_output(['git','status','--porcelain','--untracked-files=no'],text=True).strip()
 plan=json.loads((receipt/'plan.json').read_text());assert sha(receipt/'plan.json')==(receipt/'plan.sha256').read_text().split()[0]
 if phase=='freeze':
  subprocess.run(['cargo','build','--release','--offline','--manifest-path',str(receipt/'Cargo.toml')],env=env,check=True)
  dest=out/'candidate-frozen';assert not dest.exists(),'candidate already frozen';shutil.copy2(Path(env['CARGO_TARGET_DIR'])/'release/openkernel-holdout-probe',dest)
  save(out/'candidate-binary.json',dict(commit=info['candidate'],base=info['base'],sha256=sha(dest),plan_sha256=sha(receipt/'plan.json')))
  print('CANDIDATE FROZEN',info['candidate'],flush=True)
 else:
  metadata=json.loads((out/'candidate-binary.json').read_text());assert metadata['commit']==info['candidate'];assert sha(out/'candidate-frozen')==metadata['sha256']
  baseline=json.loads((out/'baseline-binary.json').read_text());assert sha(out/'baseline-frozen')==baseline['sha256']
  keys=['candidate'] if phase=='discovery' else ['baseline','candidate']
  for c in plan[phase][start:stop]:
   for key in keys:
    binary=out/(key+'-frozen');resultfile=out/(key+'-'+phase+'.json');results=json.loads(resultfile.read_text()) if resultfile.exists() else dict(binary=metadata if key=='candidate' else baseline,rows=[])
    if any(r['id']==c['id'] for r in results['rows']):continue
    row=evaluate(binary,c,key)
    results['rows'].append(row);results['counts']=dict(collections.Counter(r['status'] for r in results['rows']));results['source_valid']=sum(r['source_valid'] for r in results['rows']);results['passed']=sum(r['status']=='pass' for r in results['rows'])
    save(resultfile,results);print(key,{k:v for k,v in row.items() if k not in ['stdout','stderr']},flush=True)
