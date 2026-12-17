use openkernel_geom::{
    intersect_surfaces, KnotVector, NurbsDirection, NurbsSurface, SurfaceMeeting,
};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
fn skin(rational: bool) -> Body {
    let d = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let points = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| Vec3::new(i as f64, j as f64, 0.02 * (i * i * j * j) as f64))
        })
        .collect();
    surface_sheet(
        &NurbsSurface::new(
            d.clone(),
            d,
            points,
            rational.then(|| (0..9).map(|i| 1. + 0.001 * i as f64).collect()),
        )
        .unwrap()
        .into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap()
}
#[test]
fn nonswept_layers_change_topology_at_both_bounded_supports() {
    for (scale, angle, rational) in [(0.1, 0., false), (1., 0.4, true), (10., 0.7, false)] {
        let pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), angle).unwrap());
        let pose = pose.then(&Transform::translation(Vec3::new(-5., 4., 3.) * scale));
        let a = skin(rational);
        let b = copy_under(&a, &Transform::translation(Vec3::new(0.6, 0.5, 0.02)));
        let a = copy_under(&thicken_sheet(&a, 0.3).unwrap(), &pose);
        let b = copy_under(&thicken_sheet(&b, 0.3).unwrap(), &pose);
        let joined = unite(&a, &b).unwrap();
        let common = intersect(&a, &b).unwrap();
        let cut = subtract(&a, &b).unwrap();
        for body in [&joined, &common, &cut] {
            assert!(openkernel_topo::check(body).is_empty());
        }
        let volume = |b: &Body| mass_properties(b).unwrap().volume;
        let (va, vb, vu, vi, vd) = (
            volume(&a),
            volume(&b),
            volume(&joined),
            volume(&common),
            volume(&cut),
        );
        assert!(vu > va.max(vb) && vu < va + vb);
        assert!(vi > 0. && vd > 0.);
        assert!((va + vb - vu - vi).abs() < 1e-6 * scale.powi(3));
        assert!((va - vd - vi).abs() < 1e-6 * scale.powi(3));
        assert!(joined.census().edges > a.census().edges);
    }
}
#[test]
fn bounded_spline_intersections_end_on_real_supports() {
    let a = skin(false);
    let b = copy_under(&a, &Transform::translation(Vec3::new(0.6, 0.5, 0.02)));
    let support = |b: &Body| {
        b.surface(b.face(b.faces().next().unwrap()).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
            .clone()
    };
    let (a, b) = (support(&a), support(&b));
    for (first, second) in [(&a, &b), (&b, &a)] {
        let SurfaceMeeting::Curves(curves) = intersect_surfaces(
            first,
            second,
            [first.u_range().interval, first.v_range().interval],
            1e-8,
        )
        .unwrap() else {
            panic!("distinct supports")
        };
        assert!(!curves.is_empty());
        for c in curves {
            for i in 0..=32 {
                let p = c.point(c.range().interval.at(i as f64 / 32.));
                for s in [first, second] {
                    let (u, v) = s.parameters_of(p);
                    assert!(s.point(u, v).distance(p) < 1e-8);
                }
            }
        }
    }
}
