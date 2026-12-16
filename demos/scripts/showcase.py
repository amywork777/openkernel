import pathlib,subprocess,json,shutil,os,gzip
root=pathlib.Path(__file__).resolve().parents[2];tmp=pathlib.Path('/tmp/openkernel-showcase');(tmp/'src').mkdir(parents=True,exist_ok=True)
shutil.copyfile(root/'demos/scripts/showcase.rs',tmp/'src/main.rs')
deps='\n'.join(f'openkernel-{n} = {{path="{root}/crates/{n}"}}' for n in ['math','geom','topo','model'])
(tmp/'Cargo.toml').write_text('[package]\nname="showcase"\nversion="0.0.0"\nedition="2021"\n[workspace]\n[dependencies]\n'+deps)
cargo=str(pathlib.Path.home()/'.cargo/bin/cargo');subprocess.run([cargo,'build','--release','--offline','-j','4','--manifest-path',str(tmp/'Cargo.toml')],check=True)
out=root/'demos/public/meshes';records=[]
for name in ['blisk','ergonomic','spring','gears','exchanger','manifold','gearbox']:
 try:
  run=subprocess.run([str(tmp/'target/release/showcase'),name,str(out)],capture_output=True,text=True,timeout=150)
  if run.returncode: print(name,run.stderr[-1200:],flush=True);continue
  record=json.loads(run.stdout); raw=out/f"{name}.json"; dest=out/f"{name}.json.gz"; dest.write_bytes(gzip.compress(raw.read_bytes(),compresslevel=6,mtime=0)); raw.unlink(); record["meshFile"]=dest.name;records.append(record);print(record,flush=True)
 except subprocess.TimeoutExpired: print(name,'TIMEOUT',flush=True)
assert len(records)==7, 'Not publishing an incomplete showcase'
(root/'demos/public/showcase.json').write_text(json.dumps({'kernelRevision':subprocess.check_output(['git','rev-parse','HEAD'],text=True).strip(),'protocol':'One cold release-build sample per model, milliseconds. Build includes attempted blends; post-build topology validation and tessellation are excluded. Mesh includes per-body closure checking and assembly concatenation. Model units mm; chord 0.15 mm, angle 0.18 rad. No cross-kernel timing comparisons.','parts':records},indent=2)+'\n')
