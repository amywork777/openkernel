//! A cylindrical rim is closed in model space despite an open UV segment.
use openkernel_geom::{Circle, Curve, NurbsCurve, SpCurve, Surface, TrimmedCurve};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cylinder, mass_properties};
use openkernel_topo::Sense;
use std::f64::consts::TAU;

fn rim(shift: f64) {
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
                NurbsCurve::segment(Vec3::new(0., 3., 0.), Vec3::new(TAU, 3., 0.)).unwrap(),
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
        let shift = if sense.is_positive() {
            0.
        } else {
            shift * d.length()
        };
        let trim = TrimmedCurve::new(Curve::Sp(sp), d.low - shift, d.high - shift).unwrap();
        let c = b.add_curve(trim, sense);
        b.set_fin_curve(f, Some(c));
    }
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&text).unwrap().remove(0);
    openkernel_topo::compare(&b, &copy).unwrap();
    for f in copy.fins().filter(|&f| copy.fin(f).curve.is_some()) {
        let (curve, _) = copy.fin_curve(f).unwrap();
        let interval = copy.fin_interval(f).unwrap();
        for i in 0..=64 {
            let p = curve.point(interval.at(i as f64 / 64.));
            assert!((p.x.hypot(p.y) - 2.).abs() < 1e-12);
            assert!((p.z - 3.).abs() < 1e-12);
        }
    }
    // Exchange must preserve the computed mass. Analytic integration
    // accuracy of this parameterization is tracked in COORDINATION.md.
    let before = mass_properties(&b).unwrap();
    let m = mass_properties(&copy).unwrap();
    assert!((before.volume - m.volume).abs() < 1e-10);
    assert!((before.area - m.area).abs() < 1e-10);
}
#[test]
fn full_tolerant_rim_across_the_cylinder_seam() {
    rim(0.);
    rim(0.25);
}
