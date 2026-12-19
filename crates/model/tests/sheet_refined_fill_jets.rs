#[path = "../../bench/examples/support/refined_fill_protocol.rs"]
mod protocol;
use openkernel_geom::{NurbsCurve, Surface};
use openkernel_math::Vec3;
#[test]
fn refined_polynomial_and_homogeneous_jets_preserve_complete_fills() {
    for polygon in protocol::polygons() {
        for rational in [false, true] {
            for order in [1, 2] {
                let jets = protocol::jets(&polygon, 1., rational, order);
                let b = protocol::construct(&polygon, &jets, rational).unwrap();
                assert!(openkernel_topo::check(&b).is_empty());
                assert_eq!(b.edges().count(), polygon.len());
                let f = b.faces().next().unwrap();
                let Surface::Nurbs(s) = b
                    .surface(b.face(f).surface.unwrap())
                    .def
                    .as_basic()
                    .unwrap()
                else {
                    panic!("spline")
                };
                for i in 0..=32 {
                    for j in 0..=32 {
                        let (u, v) = (i as f64 / 32., j as f64 / 32.);
                        let a = s.derivs2(u, v);
                        for (k, (p, q)) in
                            [a.first.point, a.first.du, a.first.dv, a.duu, a.duv, a.dvv]
                                .iter()
                                .zip(protocol::expected(u, v, 1., rational))
                                .enumerate()
                        {
                            assert!(p.distance(q) < if k == 0 { 1e-6 } else { 1e-7 });
                        }
                    }
                }
            }
        }
    }
}
#[test]
fn refined_fill_constraints_do_not_relax_incompatible_or_rational_fields() {
    let polygon = protocol::polygons().remove(0);
    for rational in [false, true] {
        let jets = protocol::jets(&polygon, 1., rational, 2);
        let mut bad = jets.clone();
        let c = &bad[0].numerator.position;
        let mut points = c.points().to_vec();
        let k = points.len() / 2;
        points[k] += Vec3::Z * 0.02;
        bad[0].numerator.position =
            NurbsCurve::new(c.degree(), c.knots().clone(), points, None).unwrap();
        assert!(protocol::construct(&polygon, &bad, rational).is_err());
        let mut bad = jets.clone();
        let c = &bad[0].numerator.tangent;
        let mut weights = vec![1.; c.points().len()];
        weights[2] = 0.8;
        bad[0].numerator.tangent = NurbsCurve::new(
            c.degree(),
            c.knots().clone(),
            c.points().to_vec(),
            Some(weights),
        )
        .unwrap();
        assert!(protocol::construct(&polygon, &bad, rational).is_err());
        let mut bad = jets;
        bad[1].numerator.curvature = None;
        assert!(protocol::construct(&polygon, &bad, rational).is_err());
    }
}
