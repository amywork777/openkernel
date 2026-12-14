use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::Frame;
use openkernel_topo::{check, FaultCode, Sense};

#[test]
fn interior_knot_excursion_is_not_hidden_by_long_straight_spans() {
    let mut body = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
    let e = body.edges().next().unwrap();
    let [a, b] = body.edge_ends(e).unwrap().map(|id| body.position(id));
    let face = body.fin_face(body.edge(e).fins[0]);
    let n = body.face_normal(face, 0., 0.).unwrap();
    for height in [0., 1e-4] {
        let mut poles = [0., 0.230, 0.231, 0.232, 1.].map(|s| a.lerp(b, s));
        poles[2] += n * height;
        let knots = KnotVector::new(vec![0., 0., 0.230, 0.231, 0.232, 1., 1.]).unwrap();
        let spline = NurbsCurve::new(1, knots, poles.to_vec(), None).unwrap();
        let curve = body.add_curve(spline, Sense::Positive);
        body.set_edge_curve(e, Some(curve));
        let faults = check(&body);
        if height == 0. {
            assert!(faults.is_empty(), "{faults:?}")
        } else {
            assert!(
                faults.iter().any(|f| f.code == FaultCode::EdgeOffSurface),
                "{faults:?}"
            )
        }
    }
}

#[test]
fn half_span_excursion_is_not_hidden_by_matching_knots() {
    let mut body = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
    let e = body.edges().next().unwrap();
    let [a, b] = body.edge_ends(e).unwrap().map(|id| body.position(id));
    let face = body.fin_face(body.edge(e).fins[0]);
    let n = body.face_normal(face, 0., 0.).unwrap();
    let mut poles = [0., 0.115, 0.230, 0.231, 0.232, 0.616, 1.].map(|s| a.lerp(b, s));
    poles[3] += n * 2e-4;
    let knots = KnotVector::new(vec![0., 0., 0., 0.230, 0.230, 0.232, 0.232, 1., 1., 1.]).unwrap();
    let spline = NurbsCurve::new(2, knots, poles.to_vec(), None).unwrap();
    let curve = body.add_curve(spline, Sense::Positive);
    body.set_edge_curve(e, Some(curve));
    let faults = check(&body);
    assert!(
        faults.iter().any(|f| f.code == FaultCode::EdgeOffSurface),
        "{faults:?}"
    );
}
