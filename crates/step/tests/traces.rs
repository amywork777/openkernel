use openkernel_geom::Curve;
use openkernel_step::{read_text, read_with_traces, write_text, write_with_traces, Schema};
const BOX: &str = include_str!("../../../xt/tests/corpus/tolerant-block.x_t");

#[test]
fn one_edge_two_opposing_fin_splines() {
    let b = openkernel_xt::read_text(BOX).unwrap().remove(0);
    assert!(write_text(&b, Schema::Ap214).is_err());
    for schema in [Schema::Ap203, Schema::Ap214] {
        let file = write_with_traces(&b, schema).unwrap();
        assert_eq!(file.matches("=PCURVE(").count(), 2);
        assert_eq!(file.matches("=SURFACE_CURVE(").count(), 1);
        let ordinary = read_text(&file).unwrap().remove(0);
        assert!(ordinary.edges().all(|e| ordinary.edge(e).curve.is_some()));
        let part = read_with_traces(&file).unwrap().remove(0);
        assert_eq!(part.res_linear(), 2e-5);
        let edges: Vec<_> = part
            .edges()
            .filter(|&e| part.edge(e).tolerance.is_some())
            .collect();
        assert_eq!(edges.len(), 1);
        let edge = part.edge(edges[0]);
        assert_eq!(edge.tolerance, Some(1e-5));
        assert!(edge.curve.is_none());
        let mut rational = vec![];
        for &f in &edge.fins {
            let (Curve::Trimmed(trim), _) = part.fin_curve(f).unwrap() else {
                panic!()
            };
            let Curve::Sp(sp) = trim.basis() else {
                panic!()
            };
            rational.push(sp.uv_curve().is_rational());
        }
        rational.sort();
        assert_eq!(rational, [false, true]);
        let xt = openkernel_xt::write_text(&[&part], &Default::default()).unwrap();
        openkernel_topo::compare(&part, &openkernel_xt::read_text(&xt).unwrap()[0]).unwrap();
        let again = write_with_traces(&part, schema).unwrap();
        assert!(read_with_traces(&again).is_ok());
    }
}

#[test]
fn a_small_bow_survives_and_wrong_supports_are_rejected() {
    let bowed = BOX
        .replace("113 1 2 3 2 1 FFT", "113 2 3 2 2 1 FFF")
        .replace("45 6 114 0 0 1 6 0 2", "45 6 114 0 0 1.5 1.6e-5 3 0")
        .replace("115 2 2 128", "115 3 3 128");
    let b = openkernel_xt::read_text(&bowed).unwrap().remove(0);
    let file = write_with_traces(&b, Schema::Ap214).unwrap();
    let body = read_with_traces(&file).unwrap().remove(0);
    let edge = body
        .edges()
        .find(|&e| body.edge(e).tolerance.is_some())
        .unwrap();
    let traces: Vec<_> = body
        .edge(edge)
        .fins
        .iter()
        .map(|&f| body.fin_curve(f).unwrap().0.point(0.5))
        .collect();
    assert!((traces[0].distance(traces[1]) - 8e-6).abs() < 1e-12);
    let wrong = file.replace("1.6E-5", "0.02");
    assert_ne!(wrong, file);
    assert!(read_with_traces(&wrong).is_err());
    let pair = file
        .lines()
        .find(|s| s.contains("=SURFACE_CURVE("))
        .unwrap();
    let (first, second) = pair
        .split_once(",(")
        .unwrap()
        .1
        .split_once(')')
        .unwrap()
        .0
        .split_once(',')
        .unwrap();
    let duplicate = file.replace(pair, &pair.replace(second, first));
    assert!(read_with_traces(&duplicate).is_err());
}

mod ring {
    use super::*;
    use openkernel_geom::{Circle, NurbsCurve, SpCurve, Surface, TrimmedCurve};
    use openkernel_math::{Frame, Vec3};
    use openkernel_model::{cylinder, mass_properties};
    use openkernel_topo::Sense;
    use std::f64::consts::TAU;

    fn rim(start: f64) {
        let mut b = cylinder(&Frame::world(), 2., 3.).unwrap();
        let e = b
            .edges()
            .find(|&e| b.edge_curve(e).unwrap().0.point(0.).z == 3.)
            .unwrap();
        b.set_edge_curve(e, None);
        b.set_edge_tolerance(e, Some(1e-6)).unwrap();
        for f in b.edge(e).fins.clone() {
            let face = b.face(b.fin_face(f));
            let surface = b
                .surface(face.surface.unwrap())
                .def
                .as_basic()
                .unwrap()
                .clone();
            let (uv, sense) = match surface {
                Surface::Cylinder(_) => (
                    NurbsCurve::segment(Vec3::new(start, 3., 0.), Vec3::new(TAU + start, 3., 0.))
                        .unwrap(),
                    Sense::Negative,
                ),
                Surface::Plane(_) => (
                    NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.).unwrap())
                        .unwrap(),
                    Sense::Positive,
                ),
                _ => panic!(),
            };
            let sp = SpCurve::new(surface, uv).unwrap();
            let d = sp.range().interval;
            let trim = TrimmedCurve::new(Curve::Sp(sp), d.low, d.high).unwrap();
            let c = b.add_curve(trim, sense);
            b.set_fin_curve(f, Some(c));
        }

        let text = write_with_traces(&b, Schema::Ap214).unwrap();
        let restored = read_with_traces(&text).unwrap().remove(0);
        let e = restored
            .edges()
            .find(|&e| restored.edge(e).tolerance.is_some())
            .unwrap();
        assert!(restored.edge_ends(e).is_none());
        assert!((mass_properties(&restored).unwrap().volume - 6. * TAU).abs() < 1e-8);
        let xt = openkernel_xt::write_text(&[&restored], &Default::default()).unwrap();
        openkernel_topo::compare(&restored, &openkernel_xt::read_text(&xt).unwrap()[0]).unwrap();
    }
    #[test]
    fn closed_rims_can_start_at_different_seams() {
        rim(0.);
        rim(-TAU / 4.);
    }
}

#[test]
fn mitered_tube_keeps_both_exact_ellipses_with_cylinder_traces() {
    use openkernel_math::{Frame, Vec3};
    use openkernel_model::{block, cylinder, mass_properties, subtract};
    let stock = cylinder(&Frame::world(), 0.04, 0.10).unwrap();
    let bore = cylinder(&Frame::at(Vec3::new(0.01, 0.01, -0.01)), 0.015, 0.12).unwrap();
    let tool = Frame::from_z(Vec3::Z * 0.05, Vec3::new(0.6, 0., 1.)).unwrap();
    let tube = subtract(&stock, &bore).unwrap();
    let body = subtract(&tube, &block(&tool, 0.25, 0.25, 0.12).unwrap()).unwrap();
    let expected = mass_properties(&body).unwrap();
    // The roof z = h - slope*x has its mean height at each disk centre.
    let (outer, inner, h, slope) = (0.04_f64, 0.015_f64, 0.05, 0.6_f64);
    let bore_h = h - slope * 0.01;
    let pi = std::f64::consts::PI;
    let volume = pi * (outer * outer * h - inner * inner * bore_h);
    let ends = pi * (outer * outer - inner * inner) * (1. + 1_f64.hypot(slope));
    let walls = 2. * pi * (outer * h + inner * bore_h);
    assert!((expected.volume - volume).abs() < 1e-14);
    assert!((expected.area - ends - walls).abs() < 1e-12);
    check_ellipse_traces(&body, 2);
}

#[test]
fn hood_keeps_an_exact_ellipse_with_a_cone_trace() {
    use openkernel_math::{Frame, Vec3};
    use openkernel_model::{block, cone, subtract};
    let stock = cone(&Frame::world(), 0.035, 0.039, 0.1).unwrap();
    let tool = Frame::from_z(Vec3::Z * 0.0210002, Vec3::new(-0.6, 0., 1.)).unwrap();
    let hood = subtract(&stock, &block(&tool, 0.4, 0.4, 0.4).unwrap()).unwrap();
    check_ellipse_traces(&hood, 1);
}

fn check_ellipse_traces(body: &openkernel_topo::Body, count: usize) {
    use openkernel_model::mass_properties;
    let expected = mass_properties(body).unwrap();
    for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
        let file = write_text(body, schema).unwrap();
        assert_eq!(file.matches("=ELLIPSE(").count(), count);
        assert_eq!(file.matches("=PCURVE(").count(), count);
        assert_eq!(file.matches(".CURVE_3D.").count(), count);
        for parts in [read_text(&file), read_with_traces(&file)] {
            let copy = parts.unwrap().remove(0);
            assert!(openkernel_topo::check(&copy).is_empty());
            let actual = mass_properties(&copy).unwrap();
            assert!((actual.volume - expected.volume).abs() < 1e-14);
            assert!((actual.area - expected.area).abs() < 1e-12);
            assert!(actual.centre.distance(expected.centre) < 1e-12);
        }
    }
}
