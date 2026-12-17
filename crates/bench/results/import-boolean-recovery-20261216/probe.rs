use openkernel_math::{Frame,Vec3};
use openkernel_model::{heal_body,HealOptions,Probe,mass_properties,block,sphere,unite,intersect,subtract};
use openkernel_topo::{check,BodyKind};
fn main()->Result<(),Box<dyn std::error::Error>> {
 let args:Vec<_>=std::env::args().collect();
 let text=std::fs::read_to_string(&args[1])?;
 let bodies=match openkernel_step::read_for_healing(&text,1e-7) {
 Ok(bodies)=>bodies,
 Err(openkernel_step::Error::Unsupported(feature)) if feature=="NEXT_ASSEMBLY_USAGE_OCCURRENCE"=>{
 let graph=openkernel_step::read_graph_for_healing(&text,1e-7)?;
 let mut bodies=Vec::new(); let mut stack=vec![(0,openkernel_math::Transform::IDENTITY)];
 while let Some((assembly,placement))=stack.pop() {
 for occurrence in &graph.assemblies[assembly] {
 let transform=occurrence.transform.then(&placement);
 match occurrence.part {
 openkernel_step::Component::Body(i)=>{let mut body=graph.parts[i].clone();body.transform(&transform);bodies.push(body);},
 openkernel_step::Component::Assembly(i)=>stack.push((i,transform)),
 }
 }} bodies
 },
 Err(e)=>return Err(e.into()),
 };

 let mut body=None;
 for b in bodies {
  if b.kind()!=BodyKind::Solid {continue;}
  let h=heal_body(&b,&HealOptions{tolerance:1e-7,tiny_edge:1e-7,sliver_width:1e-7,..Default::default()})?;
  if !check(&h.body).is_empty(){return Err("invalid healed input".into());}
  body=Some(h.body);break;
 }
 let body=body.ok_or("no solid input")?;
 if args[2]=="inspect" {
  println!("body {:?}",body.census());
  for f in body.faces() {
   let surface=body.surface(body.face(f).surface.unwrap()).def.as_basic().unwrap();
   for v in body.vertices().filter(|&v|body.edges_at(v).iter().any(|&e|body.faces_of_edge(e).contains(&f))) {
    let p=body.position(v);let uv=surface.parameters_of(p);
    if surface.normal(uv.0,uv.1).is_none() {println!("missing normal {f:?} {v:?} p={p:?} uv={uv:?} surface={surface:?}");}
   }
  }
  return Ok(());
 }
 let bounds=Probe::new(&body)?.bounds();let d=bounds.max-bounds.min;let c=(bounds.max+bounds.min)*0.5;
 let tool=if args[2]=="offset_block" {
  let size=d*0.62;let center=c+Vec3::new(d.x*0.17,-d.y*0.09,d.z*0.13);
  block(&Frame::at(center-Vec3::Z*(size.z*0.5)),size.x,size.y,size.z)?
 }else{sphere(&Frame::at(c+Vec3::new(d.x*0.21,d.y*0.07,-d.z*0.15)),d.norm()*0.36)?};
 if let Some(dir)=args.get(4) {
  std::fs::create_dir_all(dir)?;
  for (name,b) in [("input",&body),("tool",&tool)] {match openkernel_step::write_text(b,openkernel_step::Schema::Ap242){Ok(text)=>std::fs::write(format!("{dir}/{name}.step"),text)?,Err(e)=>eprintln!("export {name}: {e:?}")}}
 }
 let a=mass_properties(&body)?;let b=mass_properties(&tool)?;
 println!("{{\"phase\":\"input\",\"faces\":{},\"input_volume\":{},\"tool_volume\":{}}}",body.faces().count(),a.volume,b.volume);
 let begin=std::time::Instant::now();
 let result=match args[3].as_str(){"union"=>unite(&body,&tool),"intersection"=>intersect(&body,&tool),_=>subtract(&body,&tool)};
 let result=match result {
  Ok(b)=>b,
  Err(openkernel_model::BooleanError::Empty) if args[3]!="union"=> {
   println!("{{\"phase\":\"result\",\"seconds\":{},\"faults\":0,\"volume\":0,\"bounds_ok\":true,\"faces\":0,\"empty\":true}}",begin.elapsed().as_secs_f64());return Ok(());
  },
  Err(e)=>return Err(e.into()),
 };
 if let Some(dir)=args.get(4) {match openkernel_step::write_text(&result,openkernel_step::Schema::Ap242){Ok(text)=>std::fs::write(format!("{dir}/result.step"),text)?,Err(e)=>eprintln!("export result: {e:?}")}}
 let faults=check(&result).len();let m=mass_properties(&result)?;
 let allowance=(a.area+b.area)*body.res_linear()*8.+1e-6*(a.volume+b.volume);
 let limits=match args[3].as_str(){"union"=>(a.volume.max(b.volume),a.volume+b.volume),"intersection"=>(0.,a.volume.min(b.volume)),_=>(0.,a.volume)};
 let bounds_ok=m.volume.is_finite()&&m.volume>=limits.0-allowance&&m.volume<=limits.1+allowance;
 println!("{{\"phase\":\"result\",\"seconds\":{},\"faults\":{faults},\"volume\":{},\"bounds_ok\":{bounds_ok},\"faces\":{}}}",begin.elapsed().as_secs_f64(),m.volume,result.faces().count());
 Ok(())
}
