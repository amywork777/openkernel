use openkernel_geom::{NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::{blend_sheet, mass_properties, Body, SheetJet};

fn support(body: &Body) -> &NurbsSurface {
    let face = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}
fn field(centre: Vec3, radial: f64, reverse: bool, weight_scale: f64) -> NurbsCurve {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y).unwrap();
    let curve = NurbsCurve::new(
        ring.degree(),
        ring.knots().clone(),
        ring.points().iter().map(|p| centre + *p * radial).collect(),
        Some(
            ring.weights()
                .unwrap()
                .iter()
                .map(|w| w * weight_scale)
                .collect(),
        ),
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    let curve = curve.over(0., 1.).unwrap();
    if reverse {
        curve.reversed()
    } else {
        curve
    }
}
fn jets(reverse: bool, scale: f64, order: usize) -> [SheetJet; 2] {
    let first = SheetJet {
        position: field(Vec3::ZERO, scale, reverse, 1.).elevated(3).unwrap(),
        tangent: field(Vec3::Z * (3. * scale), 0.2 * scale, reverse, 2.)
            .insert_knot(0.37)
            .unwrap(),
        curvature: (order == 2).then(|| field(Vec3::Z * (0.2 * scale), 0.1 * scale, reverse, 4.)),
    };
    let second = SheetJet {
        position: field(Vec3::Z * (3. * scale), 1.4 * scale, reverse, 8.)
            .insert_knot(0.23)
            .unwrap(),
        tangent: field(Vec3::Z * (3. * scale), 0.6 * scale, reverse, 0.5),
        curvature: (order == 2).then(|| {
            field(Vec3::Z * (-0.2 * scale), 0.2 * scale, reverse, 0.25)
                .elevated(4)
                .unwrap()
        }),
    };
    [first, second]
}
#[test]
fn periodic_rational_blends_preserve_boundary_jets_and_physical_rims() {
    for scale in [0.01, 1., 10.] {
        for reverse in [false, true] {
            for order in [1, 2] {
                let [first, second] = jets(reverse, scale, order);
                let before = [first.position.clone(), second.position.clone()];
                let body = blend_sheet(&first, &second).unwrap();
                assert!(openkernel_topo::check(&body).is_empty());
                assert_eq!(body.faces().count(), 1);
                assert_eq!(body.edges().count(), 2);
                assert_eq!(body.vertices().count(), 0);
                assert!(body.edges().all(|edge| body.edge(edge).ends.is_none()));
                let s = support(&body);
                assert_eq!(s.is_periodic(), (true, false));
                for (jet, v) in [(&first, 0.), (&second, 1.)] {
                    for i in 0..=80 {
                        let u = i as f64 / 80.;
                        let d = s.derivs2(u, v);
                        assert!(s.point(u, v).distance(jet.position.point(u)) < 1e-10 * scale);
                        assert!(d.first.dv.distance(jet.tangent.point(u)) < 1e-10 * scale);
                        if let Some(curvature) = &jet.curvature {
                            assert!(d.dvv.distance(curvature.point(u)) < 1e-9 * scale);
                        }
                    }
                }
                for i in 0..=32 {
                    let v = i as f64 / 32.;
                    assert!(s.point(0., v).distance(s.point(1., v)) < 1e-10 * scale);
                    let a = s.derivs(0., v);
                    let b = s.derivs(1., v);
                    assert!(a.du.distance(b.du) < 1e-9 * scale);
                    assert!(a.dv.distance(b.dv) < 1e-9 * scale);
                }
                for (old, new) in before.iter().zip([&first.position, &second.position]) {
                    assert_eq!(old.points(), new.points());
                    assert_eq!(old.weights(), new.weights());
                }
            }
        }
    }
}
#[test]
fn common_weight_blends_include_open_arcs_and_polynomial_rings() {
    let [first, second] = jets(false, 1., 2);
    let open = |jet: SheetJet| SheetJet {
        position: jet.position.with_periodic(false).unwrap(),
        tangent: jet.tangent.with_periodic(false).unwrap(),
        curvature: jet.curvature.map(|c| c.with_periodic(false).unwrap()),
    };
    // A genuine open rational arc, not an unmarked closed ring.
    let cut = |jet: SheetJet| SheetJet {
        position: jet.position.restricted(0., 0.2).unwrap(),
        tangent: jet.tangent.restricted(0., 0.2).unwrap(),
        curvature: jet.curvature.map(|c| c.restricted(0., 0.2).unwrap()),
    };
    let first = cut(open(first));
    let second = cut(open(second));
    let body = blend_sheet(&first, &second).unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert_eq!(support(&body).is_periodic(), (false, false));
    assert_eq!(body.edges().count(), 4);
    let ring = field(Vec3::ZERO, 1., false, 1.);
    let poly = |z| {
        NurbsCurve::new(
            ring.degree(),
            ring.knots().clone(),
            ring.points().iter().map(|p| *p + Vec3::Z * z).collect(),
            None,
        )
        .unwrap()
        .with_periodic(true)
        .unwrap()
    };
    let tangent = |_| {
        NurbsCurve::new(
            ring.degree(),
            ring.knots().clone(),
            vec![Vec3::Z * 3.; ring.points().len()],
            None,
        )
        .unwrap()
        .with_periodic(true)
        .unwrap()
    };
    let first = SheetJet {
        position: poly(0.),
        tangent: tangent(0.),
        curvature: None,
    };
    let second = SheetJet {
        position: poly(3.),
        tangent: tangent(0.),
        curvature: None,
    };
    let body = blend_sheet(&first, &second).unwrap();
    assert_eq!(body.edges().count(), 2);
    assert!(mass_properties(&body).unwrap().area > 0.);
}
#[test]
fn blends_reject_unrelated_denominators_and_mixed_periodicity() {
    let [first, mut second] = jets(false, 1., 1);
    second.tangent = second.tangent.clone().with_periodic(false).unwrap();
    assert!(blend_sheet(&first, &second).is_err());
    let [first, mut second] = jets(false, 1., 1);
    let c = &second.tangent;
    let mut weights = c.weights().unwrap().to_vec();
    weights[1] *= 1.1;
    second.tangent = NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        c.points().to_vec(),
        Some(weights),
    )
    .unwrap()
    .with_periodic(true)
    .unwrap();
    assert!(blend_sheet(&first, &second).is_err());
    let [first, mut second] = jets(false, 1., 1);
    second.curvature = Some(field(Vec3::ZERO, 0., false, 1.));
    assert!(blend_sheet(&first, &second).is_err());
}
