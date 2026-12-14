//! Joint acceptance cases for the two exchange crates.
use openkernel_corpus::{boxes::Operation::*, spherical::overlap};
use openkernel_math::Vec3;
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare, Sense};
use std::f64::consts::PI;

#[test]
fn spherical_caps_keep_their_side_across_both_formats() {
    for (op, lower_use, upper_wall) in [
        (Union, Sense::Negative, Sense::Positive),
        (Intersection, Sense::Positive, Sense::Positive),
        (Difference, Sense::Negative, Sense::Negative),
    ] {
        let expected = overlap(op);
        let file = openkernel_xt::write_text(&[&expected.body], &Default::default()).unwrap();
        let body = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(&expected.body, &body).unwrap();
        let step = write_text(&body, Schema::Ap214).unwrap();
        let copy = read_text(&step).unwrap().remove(0);
        assert!(check(&copy).is_empty());
        assert_eq!(copy.census(), body.census());
        assert_eq!(copy.census().faces, 2);
        assert_eq!(copy.census().edges, 1);
        assert_eq!(copy.census().vertices, 0);
        for f in copy.faces() {
            let face = copy.face(f);
            let surface = copy.surface(face.surface.unwrap()).def.as_basic().unwrap();
            let lower = surface.point(0., 0.).z < 0.;
            let fin = copy.fin(copy.loop_(face.loops[0]).fins()[0]);
            assert_eq!(
                fin.sense,
                if lower {
                    lower_use
                } else {
                    lower_use.flipped()
                }
            );
            let normal = copy.face_normal(f, 0., 0.).unwrap();
            let expected = if lower || upper_wall == Sense::Positive {
                Vec3::X
            } else {
                -Vec3::X
            };
            assert!(normal.distance(expected) < 1e-12);
        }
    }
}

#[test]
fn cap_integrals_obey_inclusion_exclusion() {
    let union = overlap(Union);
    let common = overlap(Intersection);
    let cut = overlap(Difference);
    let ball = 32. * PI / 3.;
    assert!((union.volume + common.volume - 2. * ball).abs() < 1e-12);
    assert!((cut.volume + common.volume - ball).abs() < 1e-12);
    assert!((union.area + common.area - 32. * PI).abs() < 1e-12);
    assert!((cut.area - 16. * PI).abs() < 1e-12);
}

#[test]
fn explicit_intersection_curve_on_two_spheres() {
    let lens = overlap(Intersection);
    let text = write_text(&lens.body, Schema::Ap214).unwrap();
    let doc = openkernel_step::part21::parse(&text).unwrap();
    let ids = |name: &str| {
        doc.data
            .iter()
            .filter_map(|(&id, parts)| (parts[0].name == name).then_some(id))
            .collect::<Vec<_>>()
    };
    let rim = ids("CIRCLE")[0];
    let surfaces = ids("SPHERICAL_SURFACE");
    let curve = format!(
        "#9999=INTERSECTION_CURVE('',#{rim},(#{},#{}),.CURVE_3D.);",
        surfaces[0], surfaces[1]
    );
    let file = text
        .replace(&format!(",#{rim},.T.)"), ",#9999,.T.)")
        .replace("ENDSEC;\nEND-ISO", &format!("{curve}\nENDSEC;\nEND-ISO"));
    assert!(file.contains(",#9999,.T.)"));
    let copy = read_text(&file).unwrap().remove(0);
    assert_eq!(copy.census(), lens.body.census());
    assert!(read_text(&file.replace(".CURVE_3D.", ".PCURVE_S1.")).is_err());
}

#[test]
fn analytic_caps_survive_production_tessellation() {
    use openkernel_corpus::mesh::measure_closed;
    use openkernel_model::{tessellate, FacetOptions};
    for op in [Intersection, Union, Difference] {
        let expected = overlap(op);
        let mesh = tessellate(&expected.body, &FacetOptions::new(0.005, 0.15)).unwrap();
        let triangles: Vec<_> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|v| v as usize))
            .collect();
        let stats = measure_closed(&mesh.points, &triangles).unwrap();
        assert_eq!(stats.euler, 2);
        assert!(
            (stats.area / expected.area - 1.).abs() < 0.01,
            "{op:?} {stats:?}"
        );
        assert!(
            (stats.signed_volume / expected.volume - 1.).abs() < 0.02,
            "{op:?} {stats:?}"
        );
    }
}

#[test]
fn retained_caps_have_analytic_mass_after_exchange() {
    for (op, z) in [(Union, 0.), (Intersection, 0.), (Difference, -16. / 11.)] {
        let expected = overlap(op);
        let text = write_text(&expected.body, Schema::Ap214).unwrap();
        let step = read_text(&text).unwrap().remove(0);
        let file = openkernel_xt::write_text(&[&step], &Default::default()).unwrap();
        let restored = openkernel_xt::read_text(&file).unwrap().remove(0);
        let m = openkernel_model::mass_properties(&restored).unwrap();
        assert!((m.area - expected.area).abs() < 1e-8, "{op:?} {m:?}");
        assert!((m.volume - expected.volume).abs() < 1e-8, "{op:?} {m:?}");
        assert!(m.centre.distance(z * Vec3::Z) < 1e-8, "{op:?} {m:?}");
        assert!((m.inertia[0][0] - m.inertia[1][1]).abs() < 1e-8);
    }
}

#[test]
fn closed_intersection_chart_keeps_its_branch_and_parameters() {
    use openkernel_geom::IntersectionCurve;
    let mut lens = overlap(Intersection).body;
    let mut spheres = lens
        .surfaces()
        .map(|s| lens.surface(s).def.as_basic().unwrap().clone())
        .collect::<Vec<_>>();
    let points = (0..=16)
        .map(|i| {
            let (y, x) = (PI * ((i % 16) as f64) / 8.).sin_cos();
            Vec3::new(x, y, 0.) * 3f64.sqrt()
        })
        .collect();
    let chart = IntersectionCurve::new(spheres.remove(0), spheres.remove(0), points, true).unwrap();
    let curve = lens.add_curve(chart, Sense::Positive);
    let rim = lens.edges().next().unwrap();
    lens.set_edge_curve(rim, Some(curve));
    let text = openkernel_xt::write_text(&[&lens, &lens], &Default::default()).unwrap();
    let decoded = openkernel_xt::read_text(&text).unwrap();
    assert_eq!(decoded.len(), 2);
    for body in decoded {
        compare(&lens, &body).unwrap();
        let id = body.edge(body.edges().next().unwrap()).curve.unwrap();
        assert_eq!(body.curve(id).def, lens.curve(curve).def);
        let step = write_text(&body, Schema::Ap214).unwrap();
        assert_eq!(step.matches("=INTERSECTION_CURVE(").count(), 1);
        assert_eq!(step.matches("=SPHERICAL_SURFACE(").count(), 2);
        let imported = read_text(&step).unwrap().remove(0);
        let edge = imported.edges().next().unwrap();
        let (master, sense) = imported.edge_curve(edge).unwrap();
        let openkernel_geom::Curve::Circle(circle) = master else {
            panic!("expected analytic circle")
        };
        assert!((circle.radius - 3f64.sqrt()).abs() < 1e-12);
        assert!(circle.normal.distance(Vec3::Z) < 1e-12);
        assert_eq!(sense, Sense::Positive);
    }
}
