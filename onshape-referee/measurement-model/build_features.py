from pathlib import Path
import os,shutil,subprocess,fcntl
root=Path.cwd();dest=Path('/tmp/openkernel-measure-probe');(dest/'src').mkdir(parents=True,exist_ok=True)
s=(root/'crates/bench/examples/part_fuzz.rs').read_text();shutil.copytree(root/'crates/bench/examples/part_fuzz',dest/'src/part_fuzz',dirs_exist_ok=True)
insert='''
    if inspect.as_deref()==Some("model-features") {
        let scale=m.volume.cbrt();
        let mesh=tessellate(&body,&FacetOptions::new(scale*0.001,0.16)).unwrap();
        let mut areas=[0.;5]; let mut vols=[0.;5]; let mut moments=[Vec3::ZERO;5];
        let mut first=Vec3::ZERO; let mut vol=0.;
        for (t,f) in mesh.triangles.iter().zip(&mesh.faces) {
            let [a,b,c]=t.map(|i|mesh.points[i as usize]-m.centre);
            let area=(b-a).cross(c-a).norm()*0.5;
            let v=a.dot(b.cross(c))/6.;
            let k=match body.surface(body.face(*f).surface.unwrap()).def.as_basic().unwrap() {
                Surface::Plane(_)=>0,Surface::Cylinder(_)=>1,Surface::Cone(_)=>2,Surface::Sphere(_)=>3,_=>4
            };
            areas[k]+=area;vols[k]+=v;moments[k]+=(a+b+c)*(area/3.);
            first+=(a+b+c)*(v/4.);vol+=v;
        }
        let measured=policy.measure(&body).unwrap();
        let shift=first/vol;
        println!("{} {} {} {} {} {}",measured.volume,measured.area,measured.centre.x,measured.centre.y,measured.centre.z,measured.estimated_spans);
        for k in 0..5 { println!("{} {} {} {} {}",vols[k]/m.volume,areas[k]/m.area,moments[k].x/m.area,moments[k].y/m.area,moments[k].z/m.area); }
        println!("{} {} {} {} {}",vol/m.volume-1.,mesh.area()/m.area-1.,shift.x,shift.y,shift.z);
        return;
    }
'''
s=s.replace('    let mesh = tessellate(&body,',insert+'    let mesh = tessellate(&body,',1)
s=s.replace('    let m = mass_properties(&body).unwrap();', '    if inspect.as_deref()==Some("faces-residuals") {\n        let probe=openkernel_model::Probe::new(&body).unwrap();\n        for l in std::io::stdin().lines() { let xyz:Vec<f64>=l.unwrap().split_whitespace().map(|s|s.parse().unwrap()).collect(); println!("{}",probe.nearest_trim(Vec3::new(xyz[0],xyz[1],xyz[2])).distance); }\n        return;\n    }\n    let m = mass_properties(&body).unwrap();')

(dest/'src/main.rs').write_text(s)
(dest/'Cargo.toml').write_text('[package]\nname="openkernel-measure-probe"\nversion="0.0.0"\nedition="2021"\n[dependencies]\n'+''.join(f'{n}={{path="{root}/{p}"}}\n' for n,p in [('openkernel-model','crates/model'),('openkernel-topo','crates/topo'),('openkernel-geom','crates/geom'),('openkernel-math','crates/math'),('openkernel-step','crates/step'),('openkernel-corpus','crates/corpus'),('openkernel-xt','xt')]))
with open('/tmp/openkernel-cargo-amy.lock','a') as f:
 fcntl.flock(f,fcntl.LOCK_EX);assert shutil.disk_usage(root).free>10*1024**3
 env=dict(os.environ,PATH='/Users/amyzhou/.cargo/bin:'+os.environ['PATH'],CARGO_BUILD_JOBS='4',CARGO_TARGET_DIR=str(root/'.referee/target-kernel-20261216'))
 subprocess.run(['cargo','build','--release','--offline','--manifest-path',str(dest/'Cargo.toml')],env=env,check=True)
 shutil.copy2(root/'.referee/target-kernel-20261216/release/openkernel-measure-probe','/tmp/ok-measure-probe-01')
