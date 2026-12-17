use openkernel_geom::{Cylinder,Sphere,Surface,SurfaceMeeting,intersect_surfaces};
use openkernel_math::{Interval,Vec3};
fn main(){
 for ratio in [10.,100.,1000.,10000.] {
  for gap in [0.1,0.3,0.6,0.9] {
   let r=0.01;let radius=r*ratio;
   let a:Surface=Cylinder::new(Vec3::ZERO,Vec3::X,r,Vec3::Z).unwrap().into();
   let b:Surface=Sphere::new(Vec3::Z*(radius+gap*r),radius,Vec3::Z,Vec3::X).unwrap().into();
   let reach=2.*(2.*radius*r).sqrt();
   let window=[Interval::new(-1.7,1.7),Interval::new(-reach,reach)];
   let found=intersect_surfaces(&a,&b,window,1e-9);
   match found { Ok(SurfaceMeeting::Curves(cs))=>println!("ratio={ratio} gap={gap} curves={} closed={:?}",cs.len(),cs.iter().map(|c|c.range().periodic).collect::<Vec<_>>()),other=>println!("ratio={ratio} gap={gap} {other:?}") }
  }
 }
}
