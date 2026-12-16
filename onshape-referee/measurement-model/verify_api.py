from pathlib import Path
import json,os,subprocess,shutil,fcntl,sys
root=Path.cwd();sys.path.insert(0,'onshape-referee');import noise
fit=json.loads(Path('onshape-referee/measurement-model/fits-01.json').read_text())['mesh'];coeff=[x[0] for x in fit['coefficients']]
p=Path('/tmp/openkernel-measure-probe/src/main.rs');s=p.read_text().replace('let mut b=body.clone();\n        for v in b.vertices().collect::<Vec<_>>() { b.set_vertex_tolerance(v,None).unwrap(); }\n        let probe=openkernel_model::Probe::new(&b).unwrap();','let probe=openkernel_model::Probe::new(&body).unwrap();').replace('probe.nearest(p).distance','probe.nearest_trim(p).distance')
s=s.replace('    let m = mass_properties(&body).unwrap();',f'''    if inspect.as_deref()==Some("mesh-reading") {{
        let r=policy.measure_with_mesh(&body,openkernel_model::MeshMeasurementModel{{volume:{coeff[0]},area:{coeff[1]},centroid:{coeff[2]}}}).unwrap();
        println!("{{}} {{}} {{}} {{}} {{}}",r.volume,r.area,r.centre.x,r.centre.y,r.centre.z);return;
    }}
    let m = mass_properties(&body).unwrap();''');p.write_text(s)
with open('/tmp/openkernel-cargo-amy.lock','a') as lock:
 fcntl.flock(lock,fcntl.LOCK_EX);assert shutil.disk_usage(root).free>10*1024**3
 env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_TARGET_DIR=str(root/'.referee/target-kernel-20261216'))
 subprocess.run(['cargo','build','--offline','--release','--manifest-path','/tmp/openkernel-measure-probe/Cargo.toml'],env=env,check=True)
 shutil.copy2(root/'.referee/target-kernel-20261216/release/openkernel-measure-probe',root/'.referee/measurement-model/api-probe-02')
exe=str(root/'.referee/measurement-model/api-probe-02');rows=json.loads(Path('onshape-referee/measurement-model/features-01.json').read_text());actual=[];maximum=0.
for row,expected in zip(rows,fit['predicted']):
 r=row['identity'];q=subprocess.run([exe,r[4],*map(str,r[5]),'parasolid-compat','mesh-reading'],capture_output=True,text=True,check=True,timeout=60);values=list(map(float,q.stdout.split()));maximum=max(maximum,max(abs(a-b) for a,b in zip(values,expected)));actual.append(values)
limits=noise.frozen()[0]
report=dict(cases=len(actual),maximum_absolute_difference_from_fitted_prediction=maximum,strict=sum(all(noise.checks(r['native'],r['baseline'][:2]+v,noise.Thresholds())) for r,v in zip(rows,actual)),calibrated=sum(all(noise.checks(r['native'],r['baseline'][:2]+v,limits)) for r,v in zip(rows,actual)),boundary=[])
for r in json.loads(Path('onshape-referee/measurement-model/boundary-01.json').read_text()):
 i=r['identity'];data=''.join(' '.join(map(str,p))+'\n' for p in r['probes']);q=subprocess.run([exe,i[4],*map(str,i[5]),'parasolid-compat','faces-residuals'],input=data,capture_output=True,text=True,check=True);value=max(map(float,q.stdout.split()));assert abs(value-r['native_forward'])<1e-12;report['boundary'].append(dict(identity=i,local_trim_max=value,cached_native_face_max=r['native_forward']))
assert maximum<1e-12 and report['strict']==94 and report['calibrated']==122
Path('onshape-referee/measurement-model/api-verification-02.json').write_text(json.dumps(report,indent=2)+'\n');print(report,flush=True)
