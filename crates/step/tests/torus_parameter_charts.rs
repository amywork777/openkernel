//! Torus pcurves may use an equivalent angular chart several turns away.
use openkernel_geom::{Curve, NurbsCurve, SpCurve, Surface, Torus};
use openkernel_math::Vec3;
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{Body, BodyKind, Sense};
use std::f64::consts::TAU;

fn patch(major: f64, scale: f64) -> Body {
    let surface = Surface::Torus(
        Torus::new(
            Vec3::new(3., -2., 1.) * scale,
            Vec3::Z,
            major * scale,
            scale,
            Vec3::X,
        )
        .unwrap(),
    );
    let uv = [
        Vec3::new(0.2, -1., 0.),
        Vec3::new(1.1, -1., 0.),
        Vec3::new(1.1, 0.3, 0.),
        Vec3::new(0.2, 0.3, 0.),
    ];
    let mut b = Body::new(BodyKind::Sheet);
    b.set_resolution(1000. * scale, 1e-7).unwrap();
    let shell = b.add_shell(b.exterior());
    let support = b.add_surface(surface.clone(), Sense::Positive);
    let face = b.add_face(Some(support), Sense::Positive, shell, shell);
    let vertices = uv.map(|p| {
        let point = b.add_point(surface.point(p.x, p.y));
        b.add_vertex(point)
    });
    let mut uses = Vec::new();
    for i in 0..4 {
        let j = (i + 1) % 4;
        let c = SpCurve::new(surface.clone(), NurbsCurve::segment(uv[i], uv[j]).unwrap()).unwrap();
        let c = b.add_curve(c, Sense::Positive);
        let e = b.add_edge(Some([vertices[i], vertices[j]]), Some(c));
        uses.push((e, Sense::Positive));
    }
    b.add_loop(face, &uses).unwrap();
    assert!(openkernel_topo::check(&b).is_empty());
    b
}

fn shift_chart(text: &str, shift: f64) -> String {
    text.lines()
        .map(|line| {
            if let Some((id, coordinates)) = line.split_once("=CARTESIAN_POINT('',(") {
                let values = coordinates
                    .trim_end_matches("));")
                    .split(',')
                    .collect::<Vec<_>>();
                if values.len() == 2 {
                    let u = values[0].parse::<f64>().unwrap();
                    let v = values[1].parse::<f64>().unwrap();
                    return format!("{id}=CARTESIAN_POINT('',({u:.17},{:.17}));", v + shift);
                }
            }
            line.to_owned()
        })
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn whole_torus_pcurves_can_change_angular_origin_without_changing_geometry() {
    for major in [0.5, 1.] {
        for scale in [0.001, 1., 100.] {
            let original = patch(major, scale);
            let file = write_text(&original, Schema::Ap214).unwrap();
            for shift in [-3. * TAU, 0., 2. * TAU] {
                let copy = read_text(&shift_chart(&file, shift)).unwrap().remove(0);
                assert!(openkernel_topo::check(&copy).is_empty());
                assert_eq!(copy.census(), original.census());
                let mass = openkernel_model::mass_properties(&copy).unwrap();
                let area = scale * scale * 0.9 * (major * 1.3 + 0.3_f64.sin() + 1_f64.sin());
                assert!((mass.area / area - 1.).abs() < 1e-10);
                for e in copy.edges() {
                    let (Curve::Sp(sp), _) = copy.edge_curve(e).unwrap() else {
                        panic!()
                    };
                    let range = sp.surface().v_range().interval;
                    assert!(sp
                        .uv_curve()
                        .points()
                        .iter()
                        .all(|p| p.y >= range.low && p.y <= range.high));
                }
            }
        }
    }
}

#[test]
fn a_torus_pcurve_crossing_the_excluded_lobe_is_not_folded() {
    let file = write_text(&patch(0.5, 1.), Schema::Ap214).unwrap();
    // A non-periodic shift enters the spindle's excluded radial branch.
    assert!(read_text(&shift_chart(&file, 2.5)).is_err());
}

#[test]
fn an_unshifted_chart_has_no_angular_translation_error_budget() {
    let b = patch(1., 1e8);
    let file = write_text(&b, Schema::Ap214).unwrap();
    // This deliberately exceeds the reader's default size box. Exercise
    // geometry decoding independently of that existing model-size limit.
    let copy = openkernel_step::read_for_healing(&file, 1e-7)
        .unwrap()
        .remove(0);
    assert!(openkernel_topo::check(&copy)
        .iter()
        .all(|f| f.code == openkernel_topo::FaultCode::OutsideSizeBox));
    assert_eq!(copy.census(), b.census());
}
