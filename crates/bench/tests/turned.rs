use openkernel_corpus::{
    mesh::measure_closed,
    turned::{filleted_boss, rounded_cup, rounded_rim, tube},
};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, tessellate, FacetOptions};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::compare;

#[test]
fn rounded_and_hollow_blanks_survive_reflection_and_exchange() {
    for (expected, euler) in [
        (rounded_rim(), 2),
        (tube(), 0),
        (filleted_boss(), 2),
        (rounded_cup(), 2),
    ] {
        let mut body = expected.body;
        for reflected in [false, true] {
            if reflected {
                let mirror = Transform::reflection(Vec3::ZERO, Vec3::new(2., -3., 1.)).unwrap();
                body.transform(&mirror);
            }
            let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
            let b = openkernel_xt::read_text(&xt).unwrap().remove(0);
            compare(&body, &b).unwrap();
            let step = write_text(&b, Schema::Ap214).unwrap();
            let part = read_text(&step).unwrap().remove(0);
            let m = mass_properties(&part).unwrap();
            assert!((m.volume - expected.volume).abs() < 1e-8, "{m:?}");
            assert!((m.area - expected.area).abs() < 1e-8, "{m:?}");
            let mesh = tessellate(&part, &FacetOptions::new(0.005, 0.15)).unwrap();
            let triangles: Vec<_> = mesh
                .triangles
                .iter()
                .map(|t| t.map(|i| i as usize))
                .collect();
            let stats = measure_closed(&mesh.points, &triangles).unwrap();
            assert_eq!(stats.euler, euler);
            assert!((stats.signed_volume / expected.volume - 1.).abs() < 0.01);
        }
    }
}

#[test]
fn concave_root_is_tangent_at_both_contact_circles() {
    use std::f64::consts::PI;
    let b = filleted_boss().body;
    let body =
        openkernel_xt::read_text(&openkernel_xt::write_text(&[&b], &Default::default()).unwrap())
            .unwrap()
            .remove(0);
    let root = body
        .faces()
        .find(|&f| {
            matches!(
                body.surface(body.face(f).surface.unwrap()).def.as_basic(),
                Some(openkernel_geom::Surface::Torus(_))
            )
        })
        .unwrap();
    for i in 0..32 {
        let a = 2. * PI * i as f64 / 32.;
        let vertical = body.face_normal(root, a, 1.5 * PI).unwrap();
        let radial = body.face_normal(root, a, PI).unwrap();
        assert!(vertical.distance(Vec3::Z) < 1e-12);
        assert!(radial.distance(Vec3::new(a.cos(), a.sin(), 0.)) < 1e-12);
    }
    // First moment of the strip about z=0 from the same disk integral.
    let moment = PI * (50. + 54. + 3. * (29. / 3. - 1.5 * PI) - 2.75);
    let m = mass_properties(&body).unwrap();
    assert!(m.centre.distance(Vec3::Z * (moment / m.volume)) < 1e-8);
}

#[test]
fn hollow_cup_integrals_are_independent_of_both_torus_seams() {
    use openkernel_geom::Surface;
    use std::f64::consts::PI;
    let expected = rounded_cup();
    // z = 1.5 + t on each shoulder. Integrate the extra t times
    // the disk area on -r <= t <= 0 for the outer and inner radii.
    let moment = |r: f64| 6.25 * r * r / 2. + 5. * r.powi(3) / 3. + r.powi(4) / 4.;
    let z = 1.5 + PI * (7. * 3.5 * 3.5 / 2. - moment(1.5) + moment(0.5)) / expected.volume;
    for mask in 0..4 {
        let mut b = rounded_cup().body;
        for face in b.faces().collect::<Vec<_>>() {
            let s = b.face(face).surface.unwrap();
            let Some(Surface::Torus(t)) = b.surface(s).def.as_basic() else {
                continue;
            };
            let bit = if t.minor_radius > 1. { 1 } else { 2 };
            if mask & bit == 0 {
                continue;
            }
            let mut torus = *t;
            torus.axis = -Vec3::Z;
            let new_s = b.add_surface(torus, b.surface(s).sense);
            b.set_face_surface(face, Some(new_s), b.face(face).sense);
        }
        let m = mass_properties(&b).unwrap();
        assert!((m.volume - expected.volume).abs() < 1e-8, "{mask}");
        assert!((m.area - expected.area).abs() < 1e-8, "{mask}");
        assert!(m.centre.distance(Vec3::Z * z) < 1e-8, "{mask}");
    }
}
