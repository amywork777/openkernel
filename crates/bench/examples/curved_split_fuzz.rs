//! Offline convex spherical-corner sweep. Arguments: valence, centre-distance
//! variation, phase, blend radius, scale, rotation, reflection, optional STEP.
//! Checks topology, closed mesh, exact-wall contact, G1 joins and XT roundtrip.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{blend_edges, intersect, mass_properties, sphere, tessellate, FacetOptions};
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let n: usize = args[1].parse().unwrap();
    let amplitude: f64 = args[2].parse().unwrap();
    let phase: f64 = args[3].parse().unwrap();
    let radius: f64 = args[4].parse().unwrap();
    let scale: f64 = args[5].parse().unwrap();
    let angle: f64 = args[6].parse().unwrap();
    let reflected: bool = args[7].parse().unwrap();
    let mut body = None;
    for i in 0..n {
        let a = std::f64::consts::TAU * i as f64 / n as f64;
        let d = 3. * (1. + amplitude * (i as f64 * 1.7 + phase).sin());
        let ball = sphere(
            &Frame::at(Vec3::new(a.cos(), a.sin(), 0.) * d),
            (d * d + 64.).sqrt(),
        )
        .unwrap();
        body = Some(match body {
            None => ball,
            Some(b) => intersect(&b, &ball).unwrap(),
        });
    }
    let mut body = body.unwrap();
    assert_eq!(body.vertices().count(), 2);
    assert!(body.vertices().all(|v| body.edges_at(v).len() == n));
    let mut pose = Transform::scaling(Vec3::ZERO, scale)
        .unwrap()
        .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), angle).unwrap());
    if reflected {
        pose = pose.then(&Transform::reflection(Vec3::ZERO, Vec3::new(2., -1., 1.)).unwrap());
    }
    pose = pose.then(&Transform::translation(Vec3::new(3., -2., 1.) * scale));
    body.transform(&pose);
    body.set_resolution(body.res_size().max(64. * scale), body.res_linear())
        .unwrap();
    let source = mass_properties(&body).unwrap();
    let t = std::time::Instant::now();
    let out = blend_edges(&body, &body.edges().collect::<Vec<_>>(), radius * scale).unwrap();
    let elapsed = t.elapsed().as_secs_f64();
    assert!(openkernel_topo::check(&out).is_empty());
    assert_eq!(out.regions().filter(|&r| out.region(r).solid).count(), 1);
    let m = mass_properties(&out).unwrap();
    assert!(m.volume < source.volume);
    let mesh = tessellate(&out, &FacetOptions::new(0.02 * scale, 0.15)).unwrap();
    assert!(mesh.is_closed());
    for e in out.edges() {
        let fs = out.faces_of_edge(e);
        assert_eq!(fs.len(), 2);
        let (curve, _) = out.edge_curve(e).unwrap();
        let span = out.edge_interval(e).unwrap();
        for i in 0..=12 {
            let p = curve.point(span.at(i as f64 / 12.));
            let normals: Vec<_> = fs
                .iter()
                .map(|&f| {
                    let s = out
                        .surface(out.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) < out.res_linear());
                    out.face_normal(f, u, v).unwrap()
                })
                .collect();
            assert!(normals[0].distance(normals[1]) < 2e-5);
        }
    }
    let xt = openkernel_xt::write_text(&[&out], &Default::default()).unwrap();
    openkernel_topo::compare(&out, &openkernel_xt::read_text(&xt).unwrap().remove(0)).unwrap();
    if let Some(path) = args.get(8) {
        std::fs::write(
            path,
            openkernel_step::write_text(&out, openkernel_step::Schema::Ap242).unwrap(),
        )
        .unwrap();
    }
    println!("{{\"n\":{n},\"blend_seconds\":{elapsed},\"volume\":{},\"area\":{},\"triangles\":{},\"faces\":{}}}",m.volume,m.area,mesh.triangles.len(),out.faces().count());
}
