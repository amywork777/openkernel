use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::Vec3;
use openkernel_model::{blend_sheet, boundary_sheet, network_sheet, Body, SheetJet};

fn line(a: Vec3, b: Vec3) -> NurbsCurve {
    NurbsCurve::segment(a, b).unwrap()
}
fn support(body: &Body) -> &openkernel_geom::NurbsSurface {
    let sid = body.face(body.faces().next().unwrap()).surface.unwrap();
    let Surface::Nurbs(s) = body.surface(sid).def.as_basic().unwrap() else {
        panic!()
    };
    s
}
fn exchange(body: &Body) {
    let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
    openkernel_topo::compare(body, &restored).unwrap();
    let step = openkernel_step::write_text(body, openkernel_step::Schema::Ap242).unwrap();
    let restored = openkernel_step::read_text(&step).unwrap().remove(0);
    assert!(openkernel_topo::check(&restored).is_empty());
    let a = support(body);
    let b = support(&restored);
    for i in 0..11 {
        for j in 0..11 {
            let (u, v) = (i as f64 / 10., j as f64 / 10.);
            assert!(a.point(u, v).distance(b.point(u, v)) < 1e-8);
        }
    }
}
#[test]
fn coons_interpolates_all_four_boundaries() {
    let bottom = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::ZERO, Vec3::new(0.5, 0., 0.4), Vec3::X],
        None,
    )
    .unwrap();
    let top = bottom.transformed(&openkernel_math::Transform::translation(
        Vec3::Y * 2. + Vec3::Z,
    ));
    let left = line(bottom.point(0.), top.point(0.));
    let right = line(bottom.point(1.), top.point(1.));
    let patch = boundary_sheet(&bottom, &right, &top, &left).unwrap();
    let s = support(&patch);
    for i in 0..101 {
        let t = i as f64 / 100.;
        for (p, q) in [
            (s.point(t, 0.), bottom.point(t)),
            (s.point(t, 1.), top.point(t)),
            (s.point(0., t), left.point(t)),
            (s.point(1., t), right.point(t)),
        ] {
            assert!(p.distance(q) < 1e-12);
        }
    }
    exchange(&patch);
    assert!(boundary_sheet(&bottom, &left, &top, &right).is_err());
}
#[test]
fn hermite_blends_match_dense_boundary_jets_through_second_order() {
    for second_order in [false, true] {
        let p = line(Vec3::ZERO, Vec3::X);
        let q = line(Vec3::new(0., 2., 1.), Vec3::new(1., 2., 1.));
        let d = line(Vec3::Y * 2., Vec3::Y * 2.);
        let e = line(Vec3::Y * 2. + Vec3::Z * 0.2, Vec3::Y * 2. - Vec3::Z * 0.2);
        let k = line(Vec3::Z, Vec3::Z * 0.5);
        let h = line(-Vec3::Z * 0.5, -Vec3::Z);
        let first = SheetJet {
            position: p.clone(),
            tangent: d.clone(),
            curvature: second_order.then(|| k.clone()),
        };
        let second = SheetJet {
            position: q.clone(),
            tangent: e.clone(),
            curvature: second_order.then(|| h.clone()),
        };
        let patch = blend_sheet(&first, &second).unwrap();
        let s = support(&patch);
        for i in 0..101 {
            let t = i as f64 / 100.;
            for (v, p, d, k) in [(0., &p, &d, &k), (1., &q, &e, &h)] {
                let jet = s.derivs2(t, v);
                assert!(jet.first.point.distance(p.point(t)) < 1e-12);
                assert!(jet.first.dv.distance(d.point(t)) < 1e-12);
                if second_order {
                    assert!(jet.dvv.distance(k.point(t)) < 1e-11);
                }
                let normal = p.derivative(t).cross(d.point(t)).normalized().unwrap();
                assert!(s.normal(t, v).unwrap().distance(normal) < 1e-12);
            }
        }
        exchange(&patch);
    }
}
#[test]
fn gordon_network_interpolates_every_input_curve() {
    let params = [0., 0.4, 1.];
    let curve = |t: f64, transpose: bool| {
        let mut pts = vec![
            Vec3::new(0., t, t * t),
            Vec3::new(0.5, t, t * t + t * 0.5),
            Vec3::new(1., t, 1. + t + t * t),
        ];
        if transpose {
            for p in &mut pts {
                std::mem::swap(&mut p.x, &mut p.y);
            }
        }
        NurbsCurve::new(2, KnotVector::bezier(2, 0., 1.).unwrap(), pts, None).unwrap()
    };
    let us: Vec<_> = params.iter().map(|&p| curve(p, false)).collect();
    let vs: Vec<_> = params.iter().map(|&p| curve(p, true)).collect();
    let patch = network_sheet(&us, &params, &vs, &params).unwrap();
    let s = support(&patch);
    for i in 0..101 {
        let t = i as f64 / 100.;
        for (j, &p) in params.iter().enumerate() {
            assert!(s.point(t, p).distance(us[j].point(t)) < 1e-11);
            assert!(s.point(p, t).distance(vs[j].point(t)) < 1e-11);
        }
    }
    exchange(&patch);
    assert!(network_sheet(&us, &[0., 0., 1.], &vs, &params).is_err());
    let mut wrong = vs.clone();
    wrong[1] = wrong[1].transformed(&openkernel_math::Transform::translation(Vec3::Z));
    assert!(network_sheet(&us, &params, &wrong, &params).is_err());
}

