use openkernel_geom::Surface;
use openkernel_math::{Frame, Interval, Transform, Vec3};
use openkernel_model::*;
use openkernel_topo::{BodyKind, Sense};
fn support(body: &Body) -> &Surface {
    body.surface(body.face(body.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
}
fn patch(u: Interval, v: Interval) -> Body {
    let solid = cone(&Frame::world(), 2., 1., 3.).unwrap();
    let face = solid
        .faces()
        .find(|&f| {
            matches!(
                solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cone(_))
            )
        })
        .unwrap();
    trim_sheet(&extract_sheet(&solid, &[face]).unwrap(), u, v).unwrap()
}
#[test]
fn conical_offsets_and_layers_keep_exact_normal_correspondence() {
    for (scale, angle) in [(0.1, 0.), (1., 0.4), (10., 0.7)] {
        let pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), angle).unwrap())
            .then(&Transform::translation(Vec3::new(3., -2., 1.) * scale));
        for whole in [false, true] {
            let u = Interval::new(
                0.2,
                if whole {
                    0.2 + std::f64::consts::TAU
                } else {
                    1.4
                },
            );
            let base = copy_under(&patch(u, Interval::new(-1.5, -0.2)), &pose);
            for reverse in [false, true] {
                let mut source = base.clone();
                if reverse {
                    source.reverse_orientation();
                }
                for d in [-0.05, 0.05] {
                    let distance = d * scale;
                    let offset = offset_sheet(&source, distance).unwrap();
                    assert!(openkernel_topo::check(&offset).is_empty());
                    assert_eq!(
                        offset.face_orientation(offset.faces().next().unwrap()),
                        Some(if reverse {
                            Sense::Negative
                        } else {
                            Sense::Positive
                        })
                    );
                    for i in 0..19 {
                        for j in 0..17 {
                            let (a, b) = (
                                u.low + u.length() * i as f64 / 18.,
                                (-1.5 + 1.3 * j as f64 / 16.) * scale,
                            );
                            let s = support(&source);
                            let expected = s.point(a, b)
                                + s.normal(a, b).unwrap()
                                    * distance
                                    * if reverse { -1. } else { 1. };
                            assert!(
                                support(&offset).point(a, b).distance(expected) < 1e-10 * scale
                            );
                        }
                    }
                    let layer = thicken_sheet(&source, distance).unwrap();
                    assert_eq!(layer.kind(), BodyKind::Solid);
                    assert!(openkernel_topo::check(&layer).is_empty());
                    assert!(mass_properties(&layer).unwrap().volume > 0.);
                }
            }
        }
    }
}
#[test]
fn surviving_band_reanchors_after_reference_circle_collapse() {
    let source = patch(Interval::new(0.2, 1.4), Interval::new(3., 5.));
    let distance = -2.5;
    let offset = offset_sheet(&source, distance).unwrap();
    for i in 0..13 {
        for j in 0..13 {
            let (u, v) = (0.2 + i as f64 / 10., 3. + j as f64 / 6.);
            let s = support(&source);
            let expected = s.point(u, v) + s.normal(u, v).unwrap() * distance;
            assert!(support(&offset).point(u, v - 3.).distance(expected) < 1e-12);
        }
    }
    let layer = thicken_sheet(&source, distance).unwrap();
    assert!(mass_properties(&layer).unwrap().volume > 0.);
    assert!(offset_sheet(&source, -4.).is_err());
    assert!(thicken_sheet(&source, -4.).is_err());
    let apex = patch(Interval::new(0.2, 1.4), Interval::new(-5.9, -5.5));
    assert!(offset_sheet(&apex, -0.1).is_err());
}

#[test]
fn periodic_conical_layers_match_normal_coordinate_volume() {
    let u = Interval::new(0.2, 0.2 + std::f64::consts::TAU);
    let v = Interval::new(-1.5, -0.2);
    let source = patch(u, v);
    let Surface::Cone(cone) = support(&source) else {
        unreachable!()
    };
    let radius_integral = cone.radius * v.length()
        + (v.high * v.high - v.low * v.low) * cone.sin_half_angle / cone.cos_half_angle * 0.5;
    // Normal-coordinate Jacobian is (radius(v) + t*cos(angle))/cos(angle).
    for distance in [-0.05, 0.05] {
        let layer = thicken_sheet(&source, distance).unwrap();
        let expected = (u.length()
            * (distance * radius_integral / cone.cos_half_angle
                + distance * distance * v.length() * 0.5))
            .abs();
        assert!((mass_properties(&layer).unwrap().volume / expected - 1.).abs() < 1e-8);
    }
}
