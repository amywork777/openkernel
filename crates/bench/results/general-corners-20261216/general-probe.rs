use openkernel_math::{Frame,Vec3};
use openkernel_model::{sphere,cylinder,intersect,unite,blend_edges,mass_properties,tessellate,FacetOptions};
fn main(){
 let args:Vec<_>=std::env::args().collect();let kind=&args[1];let mode:usize=args[2].parse().unwrap();
 let n:usize=args.get(3).map_or(4,|s|s.parse().unwrap()); let mut balls=Vec::new();
 for i in 0..n {
  let a=std::f64::consts::TAU*i as f64/n as f64;let n=Vec3::new(a.cos(),a.sin(),0.);let d=3.*(1.+0.15*(i as f64*1.7+0.4).sin());let r=(64.+d*d).sqrt();
  balls.push(if kind=="sphere" || kind=="mixed" && i%2==0 {sphere(&Frame::at(n*d),r).unwrap()} else {let axis=Vec3::Z.cross(n);cylinder(&Frame::from_z(n*d-axis*30.,axis).unwrap(),r,60.).unwrap()});
 }
 let body= match mode {
  0=>intersect(&intersect(&unite(&balls[0],&balls[1]).unwrap(),&balls[2]).unwrap(),&balls[3]),
  1=>intersect(&unite(&balls[0],&balls[1]).unwrap(),&unite(&balls[2],&balls[3]).unwrap()),
  2=>unite(&intersect(&balls[0],&balls[1]).unwrap(),&intersect(&balls[2],&balls[3]).unwrap()),
  _=>balls.iter().skip(1).try_fold(balls[0].clone(),|a,b|intersect(&a,b)),
 };
 let body=match body{Ok(b)=>b,Err(e)=>{println!("source error {e:?}");return;}};
 println!("source {:?} valences {:?}",body.census(),body.vertices().map(|v|body.edges_at(v).len()).collect::<Vec<_>>());
 let before=mass_properties(&body).unwrap();println!("source V {} A {} faults {:?}",before.volume,before.area,openkernel_topo::check(&body));
 let selected:Vec<_>=body.edges().collect();
 match blend_edges(&body,&selected,0.2){Ok(b)=>{println!("blend {:?} faults {:?}",b.census(),openkernel_topo::check(&b));let m=mass_properties(&b).unwrap();println!("V {} A {} closed {}",m.volume,m.area,tessellate(&b,&FacetOptions::new(0.02,0.15)).unwrap().is_closed());
let stem=format!(".referee/general-corners/exchange/{kind}-{n}-{mode}");
let xt=openkernel_xt::write_text(&[&b],&Default::default()).unwrap(); std::fs::write(format!("{stem}.xt"),&xt).unwrap();
let x=openkernel_xt::read_text(&xt).unwrap().remove(0);openkernel_topo::compare(&b,&x).unwrap();
let step=openkernel_step::write_text(&b,openkernel_step::Schema::Ap242).unwrap();std::fs::write(format!("{stem}.step"),&step).unwrap();
let x=openkernel_step::read_text(&step).unwrap().remove(0);println!("STEP faults {:?} V {}",openkernel_topo::check(&x),mass_properties(&x).unwrap().volume);},Err(e)=>println!("blend error {e:?}")}
 if kind=="sphere" && mode<3 {for e in selected {println!("single {:?}: {:?}",e,blend_edges(&body,&[e],0.2).map(|b|{let m=mass_properties(&b).unwrap(); (b.census(),m.volume,tessellate(&b,&FacetOptions::new(0.02,0.15)).unwrap().is_closed())}));}}
 let out=std::path::Path::new(".referee/general-corners").join(format!("{kind}-{mode}.xt"));match openkernel_xt::write_text(&[&body],&Default::default()){Ok(t)=>std::fs::write(out,t).unwrap(),Err(e)=>println!("source XT error {e:?}")}
}
