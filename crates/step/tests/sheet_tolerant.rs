mod sheet_checks;
use openkernel_geom::{Plane, Surface};
use openkernel_math::{Frame, Interval, Vec3};
use openkernel_model::*;
use sheet_checks::exchange;
fn plane(u: [f64; 2], v: [f64; 2], z: f64) -> Body {
    surface_sheet(
        &Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap().into(),
        Interval::new(u[0], u[1]),
        Interval::new(v[0], v[1]),
    )
    .unwrap()
}
#[test]
fn tolerant_partial_sewing_retains_both_face_curves() {
    let mut a = plane([0., 2.], [0., 1.], 0.);
    let edge = a
        .edges()
        .find(|&e| {
            a.edge_ends(e)
                .unwrap()
                .iter()
                .all(|&v| (a.position(v).y - 1.).abs() < 1e-9)
        })
        .unwrap();
    let fins = a.edge(edge).fins.clone();
    let (c, s) = a.edge_curve(edge).unwrap();
    let c = c.clone();
    for f in fins {
        let id = a.add_curve(c.clone(), s * a.fin(f).sense);
        a.set_fin_curve(f, Some(id));
    }
    a.set_edge_curve(edge, None);
    a.set_edge_tolerance(edge, Some(1e-6)).unwrap();
    assert!(openkernel_topo::check(&a).is_empty());
    for gap in [0., 2e-7] {
        let b = plane([0.5, 1.5], [1., 2.], gap);
        let sewn = sew_sheets(&[&a, &b]).unwrap();
        assert_eq!(sewn.census().edges, 9);
        assert_eq!(sewn.surfaces().count(), 2);
        let joined = sewn
            .edges()
            .find(|&e| sewn.edge(e).fins.len() == 2)
            .unwrap();
        assert!(sewn.edge(joined).curve.is_none());
        assert!(sewn
            .edge(joined)
            .fins
            .iter()
            .all(|&f| sewn.fin(f).curve.is_some()));
        exchange(&sewn);
        // Carrier ownership must not depend on which input is copied first.
        let reversed = sew_sheets(&[&b, &a]).unwrap();
        assert_eq!(reversed.surfaces().count(), 2);
        exchange(&reversed);
    }
    let far = plane([0.5, 1.5], [1., 2.], 2e-5);
    assert!(sew_sheets(&[&a, &far]).is_err());
}
#[test]
fn curved_tolerant_partial_sewing_and_boundary_exchange() {
    use openkernel_geom::NurbsCurve;
    let patch = |radius: f64, ur: [f64; 2], vr: [f64; 2]| {
        let solid = cylinder(&Frame::world(), radius, 3.).unwrap();
        let face = solid
            .faces()
            .find(|&f| {
                matches!(
                    solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Cylinder(_))
                )
            })
            .unwrap();
        let skin = extract_sheet(&solid, &[face]).unwrap();
        let corners = [
            Vec3::new(ur[0], vr[0], 0.),
            Vec3::new(ur[1], vr[0], 0.),
            Vec3::new(ur[1], vr[1], 0.),
            Vec3::new(ur[0], vr[1], 0.),
        ];
        let wire = (0..4)
            .map(|i| NurbsCurve::segment(corners[i], corners[(i + 1) % 4]).unwrap())
            .collect();
        trim_sheet_wires(&skin, &[wire]).unwrap()
    };
    let a = tolerant_sheet(&patch(2., [-0.4, 0.], [0., 3.]), 1e-6).unwrap();
    let b = patch(2. + 2e-7, [0., 0.4], [1., 2.]);
    exchange(&a);
    let joined = sew_sheets(&[&a, &b]).unwrap();
    assert_eq!(joined.census().edges, 9);
    exchange(&joined);
    assert!(tolerant_sheet(&a, 1e-7).is_err());
}
#[test]
fn tolerant_ring_splits_away_from_its_parameter_seam() {
    let solid = cylinder(&Frame::world(), 2., 3.).unwrap();
    let wall = solid
        .faces()
        .find(|&f| {
            matches!(
                solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                Some(Surface::Cylinder(_))
            )
        })
        .unwrap();
    let wall = tolerant_sheet(&extract_sheet(&solid, &[wall]).unwrap(), 1e-6).unwrap();
    let angle = 0.37_f64;
    let a = Vec3::new(2. * angle.cos(), 2. * angle.sin(), 2.);
    let b = Vec3::new(-a.x, -a.y, 2.);
    let profile = Profile::new(
        a,
        Vec3::Z,
        &[
            ProfileSide::Arc {
                to: b,
                centre: Vec3::Z * 2.,
                anticlockwise: true,
            },
            ProfileSide::Line { to: a },
        ],
    )
    .unwrap();
    let half = extrude(&profile, Vec3::Z).unwrap();
    let top=half.faces().find(|&f|matches!(half.surface(half.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p)) if (p.point.z-3.).abs()<1e-9)).unwrap();
    let joined = sew_sheets(&[&wall, &extract_sheet(&half, &[top]).unwrap()]).unwrap();
    exchange(&joined);
}

#[test]
fn tolerant_sewing_closed_solid_exchange() {
    let cube = block(&Frame::world(), 1., 1., 1.).unwrap();
    let sheets: Vec<_> = cube
        .faces()
        .map(|f| tolerant_sheet(&extract_sheet(&cube, &[f]).unwrap(), 1e-6).unwrap())
        .collect();
    let body = sew_sheets(&sheets.iter().collect::<Vec<_>>()).unwrap();
    assert_eq!(body.kind(), openkernel_topo::BodyKind::Solid);
    assert!((mass_properties(&body).unwrap().volume - 1.).abs() < 1e-8);
    exchange(&body);
}
