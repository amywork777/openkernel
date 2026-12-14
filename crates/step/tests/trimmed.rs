use openkernel_geom::{Curve, TrimmedCurve};
use openkernel_math::Frame;
use openkernel_model::{block, cylinder, mass_properties};
use openkernel_step::{read_text, write_text, Schema};

#[test]
fn accurate_analytic_edge_trims_keep_their_path_through_xt_then_step() {
    for mut body in [
        block(&Frame::world(), 2., 3., 4.).unwrap(),
        cylinder(&Frame::world(), 2., 4.).unwrap(),
    ] {
        let before = mass_properties(&body).unwrap();
        for e in body.edges().collect::<Vec<_>>() {
            let (basis, sense) = body.edge_curve(e).unwrap();
            let t = body.edge_interval(e).unwrap();
            let trim =
                TrimmedCurve::new(basis.clone(), t.start.min(t.end), t.start.max(t.end)).unwrap();
            let c = body.add_curve(Curve::Trimmed(trim), sense);
            body.set_edge_curve(e, Some(c));
        }
        let file = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let restored = openkernel_xt::read_text(&file).unwrap().remove(0);
        openkernel_topo::compare(&body, &restored).unwrap();
        for schema in [Schema::Ap203, Schema::Ap214] {
            let text = write_text(&restored, schema).unwrap();
            let part = read_text(&text).unwrap().remove(0);
            let after = mass_properties(&part).unwrap();
            assert!((after.volume - before.volume).abs() < 1e-9);
            assert!((after.area - before.area).abs() < 1e-9);
            assert_eq!(body.census().edges, part.census().edges);
        }
    }
}

#[test]
fn rational_subarc_preserves_its_parameters_after_xt_and_step() {
    use openkernel_geom::{KnotVector, NurbsCurve};
    let mut b = block(&Frame::world(), 2., 3., 4.).unwrap();
    let e = b.edges().next().unwrap();
    let [a, z] = b.edge_ends(e).unwrap().map(|v| b.position(v));
    // A rational quadratic line. At t=1/4 and 3/4 its affine
    // fractions are 7/22 and 15/22. The unused tails extend past
    // both vertices.
    let d = z - a;
    let c = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![a - d * (7. / 8.), a + 0.5 * d, z + d * (7. / 8.)],
        Some(vec![1., 2., 1.]),
    )
    .unwrap();
    let trim = TrimmedCurve::new(Curve::Nurbs(c.clone()), 0.25, 0.75).unwrap();
    let id = b.add_curve(Curve::Trimmed(trim), openkernel_topo::Sense::Positive);
    b.set_edge_curve(e, Some(id));
    let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let restored = openkernel_xt::read_text(&xt).unwrap().remove(0);
    let step = write_text(&restored, Schema::Ap214).unwrap();
    let copy = read_text(&step).unwrap().remove(0);
    let spline = copy
        .edges()
        .find_map(|e| match copy.edge_curve(e)?.0 {
            Curve::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    assert!(spline.is_rational());
    assert_eq!((spline.domain().low, spline.domain().high), (0.25, 0.75));
    for i in 0..=20 {
        let t = 0.25 + i as f64 / 40.;
        assert!(spline.point(t).distance(c.point(t)) < 1e-12);
    }
}
