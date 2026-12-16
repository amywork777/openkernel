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
