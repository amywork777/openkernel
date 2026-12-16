use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, copy_under, cylinder, mass_properties, subtract, torus, unite};
use openkernel_topo::{check, compare, BodyKind, FaultCode};
use openkernel_xt::{read_text, write_text};

#[test]
fn general_volume_regions_seams_and_radial_order_survive_exchange() {
    let a = cylinder(&Frame::world(), 1., 3.).unwrap();
    let b = cylinder(&Frame::at(Vec3::X * 2.), 1., 3.).unwrap();
    let base = block(&Frame::at(Vec3::new(1., 0., -0.2)), 4., 2., 0.4).unwrap();
    let line = unite(&unite(&a, &base).unwrap(), &b).unwrap();
    let ring = subtract(
        &torus(&Frame::world(), 3., 1.).unwrap(),
        &torus(&Frame::at(Vec3::Z * 0.4), 3.3, 0.5).unwrap(),
    )
    .unwrap();
    let points = subtract(
        &cylinder(&Frame::at(-Vec3::Z * 2.), 1., 4.).unwrap(),
        &cylinder(&Frame::from_z(-Vec3::X * 2., Vec3::X).unwrap(), 1., 4.).unwrap(),
    )
    .unwrap();
    for body in [line, ring, points] {
        let reflected = copy_under(
            &body,
            &Transform::reflection(Vec3::X, Vec3::new(1., 2., 3.)).unwrap(),
        );
        for body in [body, reflected] {
            assert_eq!(body.kind(), BodyKind::General);
            assert_eq!(check(&body), []);
            let expected = mass_properties(&body).unwrap();
            let mut text = write_text(&[&body], &Default::default()).unwrap();
            for _ in 0..2 {
                let copy = read_text(&text).unwrap().remove(0);
                compare(&body, &copy).unwrap();
                assert!(copy.is_volume_boundary());
                let got = mass_properties(&copy).unwrap();
                assert!((got.volume / expected.volume - 1.).abs() < 1e-12);
                assert!((got.area / expected.area - 1.).abs() < 1e-12);
                assert!(got.centre.distance(expected.centre) < 1e-10);
                text = write_text(&[&copy], &Default::default()).unwrap();
            }
            if let Some(edge) = body.edges().find(|&e| body.edge(e).fins.len() == 4) {
                let mut broken = body.clone();
                let mut fins = broken.edge(edge).fins.clone();
                fins.swap(0, 1);
                broken.set_edge_fin_order(edge, &fins).unwrap();
                assert!(check(&broken)
                    .iter()
                    .any(|f| f.code == FaultCode::RadialRegionMismatch));
                assert!(write_text(&[&broken], &Default::default()).is_err());
            }
        }
    }
}

#[test]
fn a_shifted_full_circle_trim_survives_parameter_subtraction_roundoff() {
    let w = 0.1593174122337191;
    let h = 0.21925192416283755;
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 2.278742528043533)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            -0.0703916657612319,
            -0.037_319_047_486_375_99,
            h,
        )));
    let outer = copy_under(&cylinder(&Frame::world(), 2. * w, h).unwrap(), &t);
    let tool = copy_under(
        &cylinder(&Frame::at(Vec3::new(w, 0., -h)), w, 3. * h).unwrap(),
        &t,
    );
    let body = subtract(&outer, &tool).unwrap();
    let text = write_text(&[&body], &Default::default()).unwrap();
    let copy = read_text(&text).unwrap().remove(0);
    compare(&body, &copy).unwrap();
    // A real extra turn must not be accepted as floating-point noise.
    let bad = text.replace("1.0938023963151487e1", "1.7221209270331073e1");
    assert_ne!(text, bad);
    assert!(read_text(&bad).is_err());
}
