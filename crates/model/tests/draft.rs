use openkernel_geom::{Plane, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, draft_faces, mass_properties, subtract, tessellate, unite,
    DraftError, FacetOptions,
};
use openkernel_topo::{check, Body, FaceId};
use std::f64::consts::PI;
fn walls(b: &Body) -> Vec<FaceId> {
    b.faces()
        .filter(|&f| {
            match b
                .surface(b.face(f).surface.unwrap())
                .def
                .as_basic()
                .unwrap()
            {
                Surface::Plane(p) => p.normal.dot(Vec3::Z).abs() < 0.9,
                _ => true,
            }
        })
        .collect()
}
fn neutral(z: f64) -> Plane {
    Plane::new(Vec3::Z * z, Vec3::Z, Vec3::X).unwrap()
}
fn verify(b: &Body, volume: f64) {
    assert_eq!(check(b), []);
    let m = mass_properties(b).unwrap();
    assert!(
        (m.volume - volume).abs() < 1e-8 * volume,
        "{} != {volume}",
        m.volume
    );
    assert!(tessellate(b, &FacetOptions::default()).unwrap().is_closed());
}
#[test]
fn planar_draft_preserves_neutral_section_and_reverses() {
    let b = block(&Frame::world(), 4., 6., 3.).unwrap();
    for angle in [-0.15_f64, 0.15] {
        for z in [0., 1.5, 3.] {
            let k = angle.tan();
            let a = 4. + 2. * k * z;
            let c = 6. + 2. * k * z;
            let h = 3.;
            let expected = a * c * h - k * (a + c) * h * h + 4. * k * k * h * h * h / 3.;
            let d = draft_faces(&b, &walls(&b), &neutral(z), Vec3::Z, angle).unwrap();
            verify(&d, expected);
            let restored = draft_faces(&d, &walls(&d), &neutral(z), Vec3::Z, -angle).unwrap();
            verify(&restored, 72.);
        }
    }
}
#[test]
fn round_walls_and_bores_draft_with_material_orientation() {
    for bore in [false, true] {
        let outer = cylinder(&Frame::world(), 3., 4.).unwrap();
        let b = if bore {
            subtract(&outer, &cylinder(&Frame::world(), 1., 4.).unwrap()).unwrap()
        } else {
            outer
        };
        for angle in [-0.1_f64, 0.1] {
            let d = draft_faces(&b, &walls(&b), &neutral(0.), Vec3::Z, angle).unwrap();
            let frustum = |r: f64, t: f64| PI * 4. * (r * r + r * t + t * t) / 3.;
            let expected = frustum(3., 3. - 4. * angle.tan())
                - if bore {
                    frustum(1., 1. + 4. * angle.tan())
                } else {
                    0.
                };
            verify(&d, expected);
            let restored = draft_faces(&d, &walls(&d), &neutral(0.), Vec3::Z, -angle).unwrap();
            verify(&restored, PI * 4. * if bore { 8. } else { 9. });
        }
    }
}
#[test]
fn invalid_drafts_fail_without_changing_source() {
    let b = block(&Frame::world(), 2., 3., 4.).unwrap();
    let selected = walls(&b);
    assert_eq!(
        draft_faces(&b, &selected, &neutral(0.), Vec3::ZERO, 0.1).unwrap_err(),
        DraftError::BadDirection
    );
    assert_eq!(
        draft_faces(&b, &selected, &neutral(0.), Vec3::Z, f64::NAN).unwrap_err(),
        DraftError::BadAngle
    );
    assert_eq!(
        draft_faces(&b, &selected, &neutral(0.), Vec3::X, 0.1).unwrap_err(),
        DraftError::BadNeutralPlane
    );
    let cap = b.faces().find(|f| !selected.contains(f)).unwrap();
    assert!(draft_faces(&b, &[cap], &neutral(0.), Vec3::Z, 0.1).is_err());
    assert!(draft_faces(&b, &selected, &neutral(0.), Vec3::Z, 0.7).is_err());
    verify(&b, 24.);
}

#[test]
fn one_wall_and_rotated_pull() {
    use openkernel_math::Transform;
    use openkernel_model::copy_under;
    let b = block(&Frame::world(), 4., 6., 3.).unwrap();
    let face = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::X))
        .unwrap();
    let angle = 0.12_f64;
    let d = draft_faces(&b, &[face], &neutral(0.), Vec3::Z, angle).unwrap();
    verify(&d, 72. - 6. * 3. * 3. * angle.tan() / 2.);
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
        .unwrap()
        .then(&Transform::translation(Vec3::new(4., -7., 2.)));
    let rb = copy_under(&b, &t);
    let plane = Plane::new(t.point(Vec3::ZERO), t.vector(Vec3::Z), t.vector(Vec3::X)).unwrap();
    let rd = draft_faces(&rb, &[face], &plane, t.vector(Vec3::Z), angle).unwrap();
    let expected = mass_properties(&copy_under(&d, &t)).unwrap();
    let actual = mass_properties(&rd).unwrap();
    assert!((actual.volume / expected.volume - 1.).abs() < 1e-10);
    assert!(actual.centre.distance(expected.centre) < 1e-9);
    assert!(tessellate(&rd, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

#[test]
fn round_collapse_and_unsupported_wall_are_rejected() {
    let rod = cylinder(&Frame::world(), 1., 4.).unwrap();
    assert!(draft_faces(&rod, &walls(&rod), &neutral(0.), Vec3::Z, 0.5).is_err());
    let ball = openkernel_model::sphere(&Frame::world(), 1.).unwrap();
    assert!(draft_faces(
        &ball,
        &ball.faces().collect::<Vec<_>>(),
        &neutral(0.),
        Vec3::Z,
        0.1
    )
    .is_err());
}

/// A block with rounded uprights on a plate, its walls leaning in by `k`
/// for every unit of height. A section moved in by `d` has area
/// `A - L d + pi d^2`, as the corners turn through one whole turn.
#[test]
fn rounded_pads_draft_on_a_plate() {
    let (a, c, h, r) = (36., 26., 18., 8.);
    let pad = block(&Frame::at(Vec3::Z * 8.), a, c, h).unwrap();
    let uprights: Vec<_> = pad
        .edges()
        .filter(|&e| {
            let [s, t] = pad.edge_ends(e).unwrap().map(|v| pad.position(v));
            (s.z - t.z).abs() > 1.
        })
        .collect();
    let pad = blend_edges(&pad, &uprights, r).unwrap();
    let plate = block(&Frame::world(), 90., 70., 8.).unwrap();
    let body = unite(&plate, &pad).unwrap();
    // The faces that go from the plate's top to the pad's.
    let walls: Vec<_> = body
        .faces()
        .filter(|&f| {
            let around: Vec<_> = body
                .vertices()
                .filter(|&v| {
                    let mut edges = body.edges_at(v).into_iter();
                    edges.any(|e| body.faces_of_edge(e).contains(&f))
                })
                .map(|v| body.position(v).z)
                .collect();
            around.iter().any(|&z| z > 9.) && around.iter().any(|&z| z == 8.)
        })
        .collect();
    assert!(walls.len() >= 8);
    let walls: Vec<_> = walls
        .into_iter()
        .filter(|&f| {
            body.surface(body.face(f).surface.unwrap())
                .def
                .as_basic()
                .map_or(false, |s| match s {
                    Surface::Plane(p) => p.normal.z.abs() < 0.5,
                    _ => true,
                })
        })
        .collect();
    assert_eq!(walls.len(), 8);
    let area = a * c - (4. - PI) * r * r;
    let round = 2. * (a + c) - 8. * r + 2. * PI * r;
    for angle in [0.02_f64, 0.05, 0.17, -0.05] {
        let k = angle.tan();
        let drafted = draft_faces(&body, &walls, &neutral(8.), Vec3::Z, angle).unwrap();
        let above = area * h - round * k * h * h / 2. + PI * k * k * h * h * h / 3.;
        verify(&drafted, 90. * 70. * 8. + above);
    }
}
