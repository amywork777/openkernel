use openkernel_geom::{KnotVector, NurbsCurve, Plane, Surface};
use openkernel_math::{Interval, Vec3};
use openkernel_model::*;
fn planar(u: [f64; 2], v: [f64; 2]) -> Body {
    surface_sheet(
        &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(u[0], u[1]),
        Interval::new(v[0], v[1]),
    )
    .unwrap()
}
fn exchange(b: &Body) {
    assert!(openkernel_topo::check(b).is_empty());
    let xt = openkernel_xt::write_text(&[b], &Default::default()).unwrap();
    let c = openkernel_xt::read_text(&xt).unwrap().remove(0);
    openkernel_topo::compare(b, &c).unwrap();
    let stp = openkernel_step::write_text(b, openkernel_step::Schema::Ap242).unwrap();
    let c = openkernel_step::read_text(&stp).unwrap().remove(0);
    assert!(openkernel_topo::check(&c).is_empty());
    let a = mass_properties(b).unwrap();
    let z = mass_properties(&c).unwrap();
    assert!((a.volume - z.volume).abs() < 1e-7);
    assert!((a.area - z.area).abs() < 1e-7 * a.area.max(1.));
    assert!(a.centre.distance(z.centre) < 1e-7);
}
fn polygon(points: &[[f64; 2]]) -> Vec<NurbsCurve> {
    (0..points.len())
        .map(|i| {
            let a = points[i];
            let b = points[(i + 1) % points.len()];
            NurbsCurve::segment(Vec3::new(a[0], a[1], 0.), Vec3::new(b[0], b[1], 0.)).unwrap()
        })
        .collect()
}
#[test]
fn partial_edge_sewing_preserves_area_and_inputs() {
    let a = planar([0., 2.], [0., 1.]);
    let b = planar([0.5, 1.5], [1., 2.]);
    let original = a.clone();
    let sewn = sew_sheets(&[&a, &b]).unwrap();
    assert_eq!(sewn.census().edges, 9);
    assert!((mass_properties(&sewn).unwrap().area - 3.).abs() < 1e-9);
    exchange(&sewn);
    openkernel_topo::compare(&a, &original).unwrap();
}
#[test]
fn trimmed_thickening_with_holes_and_concave_boundary() {
    let a = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::ZERO, Vec3::new(1., 0., 0.2), Vec3::new(2., 0., 0.)],
        None,
    )
    .unwrap();
    let b = a.transformed(&openkernel_math::Transform::translation(Vec3::Y * 3.));
    let sheet = ruled_sheet(&a, &b).unwrap();
    let outer = polygon(&[
        [0.1, 0.1],
        [0.9, 0.1],
        [0.9, 0.5],
        [0.7, 0.5],
        [0.7, 0.9],
        [0.1, 0.9],
    ]);
    let hole = polygon(&[[0.2, 0.2], [0.2, 0.4], [0.4, 0.4], [0.4, 0.2]]);
    let trimmed = trim_sheet_wires(&sheet, &[outer, hole]).unwrap();
    for d in [-0.05, 0.05] {
        let solid = thicken_sheet(&trimmed, d).unwrap();
        assert!(mass_properties(&solid).unwrap().volume > 0.1);
        exchange(&solid);
    }
}
#[test]
fn rational_fill_preserves_homogeneous_jets() {
    let polygon = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    let line = |a, b| NurbsCurve::segment(a, b).unwrap();
    let jets: Vec<_> = (0..4)
        .map(|i| {
            let a = polygon[i];
            let b = polygon[(i + 1) % 4];
            let n = Vec3::new(-(b[1] - a[1]), b[0] - a[0], 0.);
            let p = |a: [f64; 2]| Vec3::new(a[0], a[1], a[0] * a[1]);
            let w = |a: [f64; 2]| Vec3::X * (1. + 0.2 * a[0] + 0.3 * a[1]);
            RationalSheetJet {
                numerator: SheetJet {
                    position: line(p(a), p(b)),
                    tangent: line(
                        Vec3::new(n.x, n.y, n.x * a[1] + n.y * a[0]),
                        Vec3::new(n.x, n.y, n.x * b[1] + n.y * b[0]),
                    ),
                    curvature: Some(line(Vec3::ZERO, Vec3::ZERO)),
                },
                weight: SheetJet {
                    position: line(w(a), w(b)),
                    tangent: line(
                        Vec3::X * (0.2 * n.x + 0.3 * n.y),
                        Vec3::X * (0.2 * n.x + 0.3 * n.y),
                    ),
                    curvature: Some(line(Vec3::ZERO, Vec3::ZERO)),
                },
            }
        })
        .collect();
    let patch = rational_fill_sheet(&polygon, &jets, 3).unwrap();
    let Surface::Nurbs(s) = patch
        .surface(patch.face(patch.faces().next().unwrap()).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!()
    };
    assert!(s.is_rational());
    for i in 0..21 {
        for j in 0..21 {
            let (u, v) = (i as f64 / 20., j as f64 / 20.);
            assert!(
                s.point(u, v)
                    .distance(Vec3::new(u, v, u * v) / (1. + 0.2 * u + 0.3 * v))
                    < 1e-8
            );
            let d = s.derivs2(u, v);
            let w = 1. + 0.2 * u + 0.3 * v;
            let p = Vec3::new(u, v, u * v);
            let pu = Vec3::new(1., 0., v);
            let pv = Vec3::new(0., 1., u);
            assert!(d.first.du.distance(pu / w - p * (0.2 / (w * w))) < 1e-8);
            assert!(d.first.dv.distance(pv / w - p * (0.3 / (w * w))) < 1e-8);
            assert!(
                d.duu
                    .distance(p * (0.08 / w.powi(3)) - pu * (0.4 / w.powi(2)))
                    < 1e-8
            );
            assert!(
                d.dvv
                    .distance(p * (0.18 / w.powi(3)) - pv * (0.6 / w.powi(2)))
                    < 1e-8
            );
            assert!(
                d.duv.distance(
                    Vec3::Z / w - pu * (0.3 / w.powi(2)) - pv * (0.2 / w.powi(2))
                        + p * (0.12 / w.powi(3))
                ) < 1e-8
            );
        }
    }
    exchange(&patch);
    for scale in [1e-9, 1e9] {
        let transform = openkernel_math::Transform::scaling(Vec3::ZERO, scale).unwrap();
        let scale_jet = |j: &SheetJet| SheetJet {
            position: j.position.transformed(&transform),
            tangent: j.tangent.transformed(&transform),
            curvature: j.curvature.as_ref().map(|c| c.transformed(&transform)),
        };
        let mut scaled: Vec<_> = jets
            .iter()
            .map(|j| RationalSheetJet {
                numerator: scale_jet(&j.numerator),
                weight: scale_jet(&j.weight),
            })
            .collect();
        let equivalent = rational_fill_sheet(&polygon, &scaled, 3).unwrap();
        let e = equivalent
            .surface(
                equivalent
                    .face(equivalent.faces().next().unwrap())
                    .surface
                    .unwrap(),
            )
            .def
            .as_basic()
            .unwrap();
        assert!(e.point(0.37, 0.61).distance(s.point(0.37, 0.61)) < 1e-8);
        scaled[0].numerator.tangent = line(Vec3::X * scale, Vec3::X * scale);
        assert!(rational_fill_sheet(&polygon, &scaled, 3).is_err());
    }
    let mut invalid = jets.clone();
    invalid[0].weight.curvature = None;
    assert!(rational_fill_sheet(&polygon, &invalid, 3).is_err());
    for jet in &mut invalid {
        jet.weight = SheetJet {
            position: line(-Vec3::X, -Vec3::X),
            tangent: line(Vec3::ZERO, Vec3::ZERO),
            curvature: Some(line(Vec3::ZERO, Vec3::ZERO)),
        };
    }
    assert!(rational_fill_sheet(&polygon, &invalid, 3).is_err());
}

#[test]
fn partial_circle_sewing_splits_a_ring_without_changing_curves() {
    let cylinder = cylinder(&Frame::world(), 2., 3.).unwrap();
    let side = cylinder
        .faces()
        .find(|&f| {
            matches!(
                cylinder
                    .surface(cylinder.face(f).surface.unwrap())
                    .def
                    .as_basic(),
                Some(Surface::Cylinder(_))
            )
        })
        .unwrap();
    let wall = extract_sheet(&cylinder, &[side]).unwrap();
    let start = Vec3::new(2., 0., 2.);
    let end = Vec3::new(-2., 0., 2.);
    let profile = Profile::new(
        start,
        Vec3::Z,
        &[
            ProfileSide::Arc {
                to: end,
                centre: Vec3::Z * 2.,
                anticlockwise: true,
            },
            ProfileSide::Line { to: start },
        ],
    )
    .unwrap();
    let half = extrude(&profile, Vec3::Z).unwrap();
    let top=half.faces().find(|&f|matches!(half.surface(half.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p)) if (p.point.z-3.).abs()<1e-10)).unwrap();
    let cap = extract_sheet(&half, &[top]).unwrap();
    exchange(&sew_sheets(&[&wall, &cap]).unwrap());
}

#[test]
fn revolved_sheet_and_round_trim_thickening() {
    use openkernel_geom::Circle;
    let curve = NurbsCurve::segment(Vec3::new(2., 0., 0.), Vec3::new(2., 0., 3.)).unwrap();
    let tube = revolved_sheet(&curve, Vec3::ZERO, Vec3::Z).unwrap();
    exchange(&tube);
    let wall = thicken_sheet(&tube, 0.1).unwrap();
    assert!(
        (mass_properties(&wall).unwrap().volume
            - std::f64::consts::PI * (2.1_f64.powi(2) - 4.) * 3.)
            .abs()
            < 1e-6
    );
    exchange(&wall);
    let base = planar([-4., 4.], [-4., 4.]);
    let outer =
        NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 3.).unwrap()).unwrap();
    let inner = NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap())
        .unwrap()
        .reversed();
    let annulus = trim_sheet_wires(&base, &[vec![outer], vec![inner]]).unwrap();
    let solid = thicken_sheet(&annulus, 0.3).unwrap();
    assert!(
        (mass_properties(&solid).unwrap().volume - std::f64::consts::PI * 8. * 0.3).abs() < 1e-6
    );
    exchange(&solid);
}

#[test]
fn thicken_same_support_partition_and_creased_join() {
    let a = planar([0., 2.], [0., 1.]);
    let b = planar([0.5, 1.5], [1., 2.]);
    let sewn = sew_sheets(&[&a, &b]).unwrap();
    for d in [-0.2, 0.2] {
        let solid = thicken_sheet(&sewn, d).unwrap();
        assert!((mass_properties(&solid).unwrap().volume - 0.6).abs() < 1e-9);
        exchange(&solid);
    }
    let cube = block(&Frame::world(), 1., 1., 1.).unwrap();
    let faces = cube.faces_of_edge(cube.edges().next().unwrap());
    let sheet = extract_sheet(&cube, &faces).unwrap();
    assert!(thicken_sheet(&sheet, 0.1).is_ok());
    let mut invalid = sewn.clone();
    let edge = invalid.edges().next().unwrap();
    invalid.set_edge_curve(edge, None);
    assert!(thicken_sheet(&invalid, 0.1).is_err());
}

#[test]
fn partial_spline_sewing_and_trimmed_support_partition() {
    let a = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![Vec3::ZERO, Vec3::new(1., 0., 0.2), Vec3::new(2., 0., 0.)],
        None,
    )
    .unwrap();
    let b = a.transformed(&openkernel_math::Transform::translation(Vec3::Y * 3.));
    let base = ruled_sheet(&a, &b).unwrap();
    let left = trim_sheet(&base, Interval::new(0., 1.), Interval::new(0., 0.5)).unwrap();
    let right = trim_sheet(&base, Interval::new(0.25, 0.75), Interval::new(0.5, 1.)).unwrap();
    let joined = sew_sheets(&[&left, &right]).unwrap();
    assert_eq!(joined.census().edges, 9);
    assert_eq!(joined.surfaces().count(), 1);
    exchange(&joined);
    let thick = thicken_sheet(&joined, 0.05).unwrap();
    assert!(mass_properties(&thick).unwrap().volume > 0.2);
    exchange(&thick);
}
