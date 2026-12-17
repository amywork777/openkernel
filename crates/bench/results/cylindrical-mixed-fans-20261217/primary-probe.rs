use openkernel_math::{Frame,Vec3};
use openkernel_model::{sphere,cylinder,intersect,unite,blend_edges,mass_properties,tessellate,FacetOptions};
fn main(){
 let args:Vec<_>=std::env::args().collect();let kind=&args[1];let mode:usize=args[2].parse().unwrap();
 let n:usize=args.get(3).map_or(4,|s|s.parse().unwrap());
 let scale:f64=args.get(4).map_or(1.,|s|s.parse().unwrap());
 let pose:usize=args.get(5).map_or(0,|s|s.parse().unwrap());
 let frame=if pose==0 {Frame::world()} else {Frame::from_z(Vec3::new(12.,-4.,8.)*scale,Vec3::new(1.,2.,3.)).unwrap()};
 let radius:f64=args.get(6).map_or(0.2,|s|s.parse().unwrap());
 let mut balls=Vec::new();
 for i in 0..n {
  let a=std::f64::consts::TAU*i as f64/n as f64;let n=frame.vector(a.cos(),a.sin(),0.);let d=3.*(1.+0.15*(i as f64*1.7+0.4).sin())*scale;let r=(64.*scale*scale+d*d).sqrt();
  balls.push(if kind=="sphere" || kind=="mixed" && i%2==0 {sphere(&Frame::at(frame.origin()+n*d),r).unwrap()} else {let axis=frame.z().cross(n);cylinder(&Frame::from_z(frame.origin()+n*d-axis*(30.*scale),axis).unwrap(),r,60.*scale).unwrap()});
 }
 let combine=|items:&[openkernel_topo::Body],union:bool|items.iter().skip(1).try_fold(items[0].clone(),|a,b|if union {unite(&a,b)}else{intersect(&a,b)});
 let body=match mode {
  0=>balls[2..].iter().try_fold(unite(&balls[0],&balls[1]).unwrap(),|a,b|intersect(&a,b)),
  1=>intersect(&combine(&balls[..n/2],true).unwrap(),&combine(&balls[n/2..],true).unwrap()),
  2=>unite(&combine(&balls[..n/2],false).unwrap(),&combine(&balls[n/2..],false).unwrap()),
  _=>combine(&balls,false),
 };
 let body=match body{Ok(b)=>b,Err(e)=>{println!("source error {e:?}");return;}};
 println!("source {:?} valences {:?}",body.census(),body.vertices().map(|v|body.edges_at(v).len()).collect::<Vec<_>>());
 assert!(openkernel_topo::check(&body).is_empty());
 let before=mass_properties(&body).unwrap();println!("source V {} A {} faults {:?}",before.volume,before.area,openkernel_topo::check(&body));
 let selected:Vec<_>=body.edges().filter(|&e| {
let [a,b]=*<&[_;2]>::try_from(body.edge(e).fins.as_slice()).unwrap();
let (curve,_)=body.edge_curve(e).unwrap();let span=body.edge_interval(e).unwrap();let(p,d)=curve.point_and_derivative(span.at(0.5));
let ns=[a,b].map(|h|{let f=body.fin_face(h);let s=body.surface(body.face(f).surface.unwrap()).def.as_basic().unwrap();s.normal_near(p).unwrap()*body.face_orientation(f).unwrap().sign()});
let rise=ns[1].dot(ns[0].cross(d.normalized().unwrap()*(span.end-span.start).signum()*body.fin(a).sense.sign()));
rise> 1e-6
}).collect(); println!("selected primary {:?}",selected);
 match blend_edges(&body,&selected,radius*scale){Ok(b)=>{assert!(openkernel_topo::check(&b).is_empty());assert_eq!(b.regions().filter(|&r|b.region(r).solid).count(),1);assert!(tessellate(&b,&FacetOptions::new(0.02*scale,0.15)).unwrap().is_closed());println!("blend {:?} faults {:?}",b.census(),openkernel_topo::check(&b));let m=mass_properties(&b).unwrap();println!("V {} A {} closed {}",m.volume,m.area,tessellate(&b,&FacetOptions::new(0.02*scale,0.15)).unwrap().is_closed());
let mut gap:f64=0.;let mut angular:f64=0.;let mut wall_normal:f64=0.;let mut wall_rails=0;
let walls:Vec<_>=body.faces_of_edge(selected[0]).iter().map(|&f|body.surface(body.face(f).surface.unwrap()).def.as_basic().unwrap().clone()).collect();
for e in b.edges() {
let fs=b.faces_of_edge(e);
let is_wall_contact=fs.iter().any(|&f|matches!(b.surface(b.face(f).surface.unwrap()).def.as_basic(),Some(openkernel_geom::Surface::Torus(_))))
&&fs.iter().any(|&f|walls.contains(b.surface(b.face(f).surface.unwrap()).def.as_basic().unwrap()));
if is_wall_contact {wall_rails+=1;}
let (c,_)=b.edge_curve(e).unwrap();let span=b.edge_interval(e).unwrap();
for i in 0..=24 {let p=c.point(span.at(i as f64/24.));let mut normals=Vec::new();
for f in b.faces_of_edge(e) {let s=b.surface(b.face(f).surface.unwrap()).def.as_basic().unwrap();let (u,v)=s.parameters_of(p);gap=gap.max(s.point(u,v).distance(p));normals.push(b.face_normal(f,u,v).unwrap());}
assert_eq!(normals.len(),2);angular=angular.max(normals[0].distance(normals[1]));if is_wall_contact {wall_normal=wall_normal.max(normals[0].distance(normals[1]));}}}
println!("edge support max_gap {gap} sharp_inclusive_normal {angular} tolerance {}",b.res_linear());
println!("wall contact rails {wall_rails} G1 max_normal {wall_normal}");
assert_eq!(wall_rails,2);assert!(wall_normal<2e-5);
assert!(gap<=b.res_linear());
std::fs::create_dir_all(".referee/mixed-fan-primary/exchange").unwrap();
let stem=format!(".referee/mixed-fan-primary/exchange/{kind}-{n}-{mode}-{scale}-{pose}-{radius}");
let xt=openkernel_xt::write_text(&[&b],&Default::default()).unwrap(); std::fs::write(format!("{stem}.xt"),&xt).unwrap();
let x=openkernel_xt::read_text(&xt).unwrap().remove(0);openkernel_topo::compare(&b,&x).unwrap();
let step=openkernel_step::write_text(&b,openkernel_step::Schema::Ap242).unwrap();std::fs::write(format!("{stem}.step"),&step).unwrap();
let x=openkernel_step::read_text(&step).unwrap().remove(0);assert!(openkernel_topo::check(&x).is_empty());assert!((mass_properties(&x).unwrap().volume-m.volume).abs()<1e-8*m.volume);println!("STEP faults {:?} V {}",openkernel_topo::check(&x),mass_properties(&x).unwrap().volume);},Err(e)=>println!("blend error {e:?}")}
}
