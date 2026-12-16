//! Exact intersection bodies retain their geometry; STEP gets bounded splines.
use openkernel_geom::Curve;
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{cylinder, mass_properties, sphere, split_by_plane, subtract, torus};
use openkernel_step::{read_text, write_text_with_options, Schema, WriteOptions};
use openkernel_topo::{check, Body};
fn bodies() -> [Body; 2] {
    [
        subtract(
            &sphere(&Frame::world(), 0.04).unwrap(),
            &cylinder(&Frame::at(Vec3::new(0.012, 0.003, -0.08)), 0.009, 0.16).unwrap(),
        )
        .unwrap(),
        split_by_plane(
            &torus(&Frame::world(), 0.04, 0.009).unwrap(),
            Vec3::X * 0.012,
            Vec3::new(1., 0.3, 1.47),
        )
        .unwrap()
        .below
        .unwrap(),
    ]
}
#[test]
fn intersection_splines_meet_export_tolerance_and_preserve_mass() {
    for body in bodies().into_iter().chain(bodies().map(|b| {
        openkernel_model::copy_under(
            &b,
            &Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 1.47)
                .unwrap()
                .then(&Transform::translation(Vec3::new(0.09, 0.02, 0.30))),
        )
    })) {
        let before = mass_properties(&body).unwrap();
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let tolerance = 1e-10;
            let text = write_text_with_options(
                &body,
                schema,
                &WriteOptions {
                    intersection_tolerance: Some(tolerance),
                },
            )
            .unwrap();
            assert!(text.contains("B_SPLINE_CURVE_WITH_KNOTS"));
            assert!(text.contains("PCURVE("));
            let imported = read_text(&text).unwrap().remove(0);
            assert_eq!(check(&imported), []);
            let after = mass_properties(&imported).unwrap();
            assert!(
                (before.volume / after.volume - 1.).abs() < 1e-7,
                "{before:?} != {after:?}"
            );
            assert!(
                (before.area / after.area - 1.).abs() < 1e-7,
                "{before:?} != {after:?}"
            );
            for edge in body.edges() {
                let Some((Curve::Intersection(exact), _)) = body.edge_curve(edge) else {
                    continue;
                };
                let spline = imported
                    .edges()
                    .filter_map(|e| imported.edge_curve(e))
                    .map(|(c, _)| c)
                    .filter(|c| matches!(c, Curve::Nurbs(_)))
                    .min_by(|a, b| {
                        let p = exact.point(exact.domain().low);
                        a.point(a.parameter_of(p))
                            .distance(p)
                            .total_cmp(&b.point(b.parameter_of(p)).distance(p))
                    })
                    .unwrap();
                for i in 0..=2048 {
                    let t = exact.domain().low + exact.domain().length() * i as f64 / 2048.;
                    assert!(
                        exact.point(t).distance(spline.point(t)) < tolerance,
                        "at {t}"
                    );
                }
            }
        }
        assert_eq!(mass_properties(&body).unwrap(), before);
    }
}
#[test]
fn invalid_or_unattainable_tolerances_fail() {
    let [body, _] = bodies();
    for tolerance in [0., -1., f64::NAN, f64::INFINITY, 1e-30] {
        assert!(write_text_with_options(
            &body,
            Schema::Ap214,
            &WriteOptions {
                intersection_tolerance: Some(tolerance)
            }
        )
        .is_err());
    }
}

#[test]
fn transformed_oblique_torus_roundtrip() {
    let (w, r, x, y, h, q) = (
        0.22926523879392545,
        0.043055526267171025,
        0.09276670356351792,
        0.02244278037144158,
        0.3045711165304496,
        1.4737394454793546,
    );
    let b = split_by_plane(
        &torus(&Frame::world(), w, r).unwrap(),
        Vec3::new(x, y, 0.),
        Vec3::new(1., 0.3, q),
    )
    .unwrap()
    .below
    .unwrap();
    let b = openkernel_model::copy_under(
        &b,
        &Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
            .unwrap()
            .then(&Transform::translation(Vec3::new(x, y, h))),
    );
    let text = openkernel_step::write_text(&b, Schema::Ap214).unwrap();
    let read = read_text(&text).unwrap().remove(0);
    for (a, z) in b.edges().zip(read.edges()) {
        let (c, _) = b.edge_curve(a).unwrap();
        let (d, _) = read.edge_curve(z).unwrap();
        let ia = b.edge_interval(a).unwrap();
        let iz = read.edge_interval(z).unwrap();
        let max = (0..=1024)
            .map(|k| {
                c.point(ia.at(k as f64 / 1024.))
                    .distance(d.point(iz.at(k as f64 / 1024.)))
            })
            .fold(0., f64::max);
        assert!(max < 1e-10);
    }
    let a = mass_properties(&b).unwrap();
    let z = mass_properties(&read).unwrap();
    assert!((a.volume / z.volume - 1.).abs() < 1e-8, "{a:?} != {z:?}");
    assert!(a.centre.distance(z.centre) < 1e-9);
    // Moving a plane's parameter origin along the same plane must not
    // amplify the tiny off-surface residual of an exchanged space spline.
    let mut moved = read.clone();
    for face in read.faces() {
        if let Some(openkernel_geom::Surface::Plane(p)) = read
            .surface(read.face(face).surface.unwrap())
            .def
            .as_basic()
        {
            let plane =
                openkernel_geom::Plane::new(p.point + p.x_axis * 100., p.normal, p.x_axis).unwrap();
            let sid = moved.add_surface(plane, openkernel_topo::Sense::Positive);
            moved.set_face_surface(face, Some(sid), read.face_orientation(face).unwrap());
        }
    }
    let m = mass_properties(&moved).unwrap();
    assert!((m.volume / z.volume - 1.).abs() < 1e-9);
    assert!(m.centre.distance(z.centre) < 1e-9);
}

#[test]
fn small_intersections_keep_relative_mass_accuracy() {
    let b = split_by_plane(
        &torus(&Frame::world(), 0.0103, 0.00056).unwrap(),
        Vec3::new(0.001, 0.00072, 0.),
        Vec3::new(1., 0.3, 0.374),
    )
    .unwrap()
    .below
    .unwrap();
    let a = mass_properties(&b).unwrap();
    let text = openkernel_step::write_text(&b, Schema::Ap242).unwrap();
    let imported = read_text(&text).unwrap().remove(0);
    let z = mass_properties(&imported).unwrap();
    assert!((a.volume / z.volume - 1.).abs() < 1e-8);
    assert!((a.area / z.area - 1.).abs() < 1e-8);
    assert!(a.centre.distance(z.centre) < 1e-9);
}

#[test]
fn trimmed_intersection_export_crosses_the_periodic_seam() {
    use openkernel_geom::TrimmedCurve;
    let [mut b, _] = bodies();
    let expected = mass_properties(&b).unwrap();
    for edge in b.edges().collect::<Vec<_>>() {
        let (curve, sense) = b.edge_curve(edge).unwrap();
        let Curve::Intersection(branch) = curve else {
            continue;
        };
        let domain = branch.domain();
        let start = domain.low + 0.37 * domain.length();
        let trimmed = TrimmedCurve::new(curve.clone(), start, start + domain.length()).unwrap();
        let id = b.add_curve(Curve::Trimmed(trimmed), sense);
        b.set_edge_curve(edge, Some(id));
    }
    assert_eq!(check(&b), []);
    let text = openkernel_step::write_text(&b, Schema::Ap214).unwrap();
    let imported = read_text(&text).unwrap().remove(0);
    let actual = mass_properties(&imported).unwrap();
    assert!((actual.volume / expected.volume - 1.).abs() < 1e-8);
    assert!((actual.area / expected.area - 1.).abs() < 1e-8);
}
