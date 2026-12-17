use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;

fn bowl(scale: f64, pose: &Transform, rational: bool) -> Body {
    let dir = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let z = [0.5, -0.5, 0.5];
    let points = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| {
                pose.point(Vec3::new(i as f64 - 1., j as f64 - 1., z[i] + z[j]) * scale)
            })
        })
        .collect();
    let weights = rational.then(|| (0..9).map(|i| 1. + 0.001 * i as f64).collect());
    let n = NurbsSurface::new(dir.clone(), dir, points, weights).unwrap();
    surface_sheet(&n.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap()
}
#[test]
fn continuous_focal_bounds_cover_rational_scale_and_pose_controls() {
    for scale in [0.01, 1., 10.] {
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
            .unwrap()
            .then(&Transform::translation(Vec3::new(3., -2., 4.)));
        for rational in [false, true] {
            let skin = bowl(scale, &pose, rational);
            for d in [-0.2, 0., 0.2] {
                assert_eq!(
                    certify_sheet_offset(&skin, d * scale).unwrap(),
                    SheetOffsetRegularity::Certified,
                    "scale{scale} rational{rational} d{d}"
                );
            }
            assert_eq!(
                certify_sheet_offset(&skin, 1.1 * scale).unwrap(),
                SheetOffsetRegularity::Unresolved
            );
        }
    }
}
#[test]
fn exact_focal_contact_and_bad_inputs_are_not_certified() {
    let skin = bowl(1., &Transform::IDENTITY, false);
    assert_eq!(
        certify_sheet_offset(&skin, 1.).unwrap(),
        SheetOffsetRegularity::Unresolved
    );
    assert!(certify_sheet_offset(&skin, f64::NAN).is_err());
    let cube = block(&openkernel_math::Frame::world(), 1., 1., 1.).unwrap();
    assert!(certify_sheet_offset(&cube, 0.1).is_err());
}

#[test]
fn focal_distance_follows_face_orientation() {
    let mut skin = bowl(1., &Transform::IDENTITY, false);
    assert_eq!(
        certify_sheet_offset(&skin, -1.1).unwrap(),
        SheetOffsetRegularity::Certified
    );
    skin.reverse_orientation();
    assert!(openkernel_topo::check(&skin).is_empty());
    assert_eq!(
        certify_sheet_offset(&skin, -1.1).unwrap(),
        SheetOffsetRegularity::Unresolved
    );
    assert_eq!(
        certify_sheet_offset(&skin, 1.1).unwrap(),
        SheetOffsetRegularity::Certified
    );
}
#[test]
fn c2_multispan_charts_are_covered_but_crease_joins_are_unresolved() {
    for multiplicity in [1, 3] {
        let knots =
            KnotVector::new([vec![0.; 4], vec![0.5; multiplicity], vec![1.; 4]].concat()).unwrap();
        let count = 4 + multiplicity;
        let u = NurbsDirection {
            degree: 3,
            knots,
            count,
        };
        let v = NurbsDirection {
            degree: 2,
            knots: KnotVector::bezier(2, 0., 1.).unwrap(),
            count: 3,
        };
        let points = (0..count)
            .flat_map(|i| {
                (0..3).map(move |j| Vec3::new(i as f64, j as f64, 0.01 * (i * i + j * j) as f64))
            })
            .collect();
        let n = NurbsSurface::new(u, v, points, None).unwrap();
        let skin = surface_sheet(&n.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap();
        assert_eq!(
            certify_sheet_offset(&skin, 0.1).unwrap(),
            if multiplicity == 1 {
                SheetOffsetRegularity::Certified
            } else {
                SheetOffsetRegularity::Unresolved
            }
        );
    }
}

#[test]
fn a_focal_event_inside_a_tiny_knot_span_cannot_hide_between_probes() {
    let k = [
        vec![0.; 4],
        (0..9).map(|i| 0.5 + i as f64 * 1e-5).collect(),
        vec![1.; 4],
    ]
    .concat();
    let count = k.len() - 4;
    let points = (0..count)
        .flat_map(|i| {
            let x = (k[i + 1] + k[i + 2] + k[i + 3]) / 3.;
            (0..2).map(move |j| Vec3::new(x, j as f64, if i == 6 { 1e-8 } else { 0. }))
        })
        .collect();
    let n = NurbsSurface::new(
        NurbsDirection {
            degree: 3,
            knots: KnotVector::new(k).unwrap(),
            count,
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        },
        points,
        None,
    )
    .unwrap();
    let curvature = n.derivs2(0.50004, 0.5).normal_curvature(1., 0.).unwrap();
    assert!(curvature.abs() > 1.);
    let distance = 2. / curvature;
    let skin = surface_sheet(&n.into(), range(), range()).unwrap();
    assert_eq!(
        certify_sheet_offset(&skin, distance).unwrap(),
        SheetOffsetRegularity::Unresolved
    );
    fn range() -> Interval {
        Interval::new(0., 1.)
    }
}

#[test]
fn a_local_focal_certificate_does_not_claim_global_injectivity() {
    let u = NurbsDirection {
        degree: 3,
        knots: KnotVector::bezier(3, 0., 1.).unwrap(),
        count: 4,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let points = [(-1., 0.), (2., 2.), (-2., 2.), (1., 0.)]
        .into_iter()
        .flat_map(|(x, y)| [Vec3::new(x, y, 0.), Vec3::new(x, y, 1.)])
        .collect();
    let n = NurbsSurface::new(u, v, points, None).unwrap();
    let r = Interval::new(0., 1.);
    let skin = surface_sheet(&n.into(), r, r).unwrap();
    assert_eq!(
        certify_sheet_offset(&skin, 0.01).unwrap(),
        SheetOffsetRegularity::Certified
    );
    assert_eq!(
        certify_sheet_injective(&skin).unwrap(),
        SheetInjectivity::Unresolved
    );
}
