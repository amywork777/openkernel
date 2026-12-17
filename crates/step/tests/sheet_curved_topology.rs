mod sheet_checks;
use openkernel_math::{Transform, Vec3};
use openkernel_model::*;
use sheet_checks::exchange;
#[test]
fn circular_wall_bands_collapse_without_inverting_the_inner_cap() {
    let start = Vec3::new(-2., -1., 0.);
    let profile = Profile::new(
        start,
        Vec3::Z,
        &[
            ProfileSide::Line {
                to: Vec3::new(2., -1., 0.),
            },
            ProfileSide::Arc {
                to: Vec3::new(2., 1., 0.),
                centre: Vec3::X * 2.,
                anticlockwise: true,
            },
            ProfileSide::Line {
                to: Vec3::new(-2., 1., 0.),
            },
            ProfileSide::Arc {
                to: start,
                centre: Vec3::X * -2.,
                anticlockwise: true,
            },
        ],
    )
    .unwrap();
    let solid = extrude(&profile, Vec3::Z * 3.).unwrap();
    let faces: Vec<_> = solid
        .faces()
        .filter(|&f| solid.face_normal(f, 0., 0.).unwrap().z.abs() < 0.5)
        .collect();
    let sheet = extract_sheet(&solid, &faces).unwrap();
    for d in [0.2, 1., 1.5] {
        for scale in [0.5, 1., 2.] {
            let pose = Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.3).unwrap());
            let layer = thicken_sheet(&copy_under(&sheet, &pose), -d * scale).unwrap();
            let r = (1. - d).max(0.);
            let expected = ((8. + std::f64::consts::PI) - (8. * r + std::f64::consts::PI * r * r))
                * 3.
                * scale.powi(3);
            let actual = mass_properties(&layer).unwrap().volume;
            assert!(
                (actual - expected).abs() < 1e-6,
                "d={d} scale={scale} actual={actual} expected={expected}"
            );
            exchange(&layer);
        }
    }
}

#[test]
fn smooth_nonconvex_arc_walls_split_and_then_remove_the_cavity() {
    let p: Vec<_> = [
        (0., 0.),
        (2., 0.),
        (2., 0.75),
        (4., 0.75),
        (4., 0.),
        (6., 0.),
        (6., 3.),
        (4., 3.),
        (4., 2.25),
        (2., 2.25),
        (2., 3.),
        (0., 3.),
    ]
    .into_iter()
    .map(|(x, y)| Vec3::new(x, y, 0.))
    .collect();
    let r = 0.125;
    let n = p.len();
    let mut exits = Vec::new();
    let mut entries = Vec::new();
    let mut arcs = Vec::new();
    for i in 0..n {
        let incoming = (p[i] - p[(i + n - 1) % n]).normalized().unwrap();
        let outgoing = (p[(i + 1) % n] - p[i]).normalized().unwrap();
        let ccw = incoming.cross(outgoing).z > 0.;
        let entry = p[i] - incoming * r;
        let exit = p[i] + outgoing * r;
        let centre = entry + Vec3::Z.cross(incoming) * if ccw { r } else { -r };
        entries.push(entry);
        exits.push(exit);
        arcs.push(ProfileSide::Arc {
            to: exit,
            centre,
            anticlockwise: ccw,
        });
    }
    let sides: Vec<_> = (0..n)
        .flat_map(|i| [ProfileSide::Line { to: entries[i] }, arcs[i]])
        .collect();
    let solid = extrude(
        &Profile::new(exits[n - 1], Vec3::Z, &sides).unwrap(),
        Vec3::Z * 2.,
    )
    .unwrap();
    let faces: Vec<_> = solid
        .faces()
        .filter(|&f| solid.face_normal(f, 0., 0.).unwrap().z.abs() < 0.5)
        .collect();
    let sheet = extract_sheet(&solid, &faces).unwrap();
    let total = 2. * (15. - (4. - std::f64::consts::PI) * r * r);
    let mut previous = 0.;
    for (d, loops) in [(0.1, 2), (0.8, 3), (2., 1)] {
        let layer = thicken_sheet(&sheet, -d).unwrap();
        let volume = mass_properties(&layer).unwrap().volume;
        assert!(volume > previous && volume <= total + 1e-7);
        previous = volume;
        let caps: Vec<_> = layer
            .faces()
            .filter(|&f| layer.face_normal(f, 0., 0.).unwrap().z.abs() > 0.9)
            .collect();
        assert_eq!(caps.len(), 2);
        assert!(
            caps.iter().all(|&f| layer.face(f).loops.len() == loops),
            "d={d}"
        );
        if d == 2. {
            assert!((volume - total).abs() < 1e-7);
        }
        exchange(&layer);
    }
}

#[test]
fn open_cylindrical_skin_closes_its_radial_cavity() {
    let solid = cylinder(&openkernel_math::Frame::world(), 2., 3.).unwrap();
    let face = solid
        .faces()
        .find(|&f| {
            matches!(
                solid.surface(solid.face(f).surface.unwrap()).def.as_basic(),
                Some(openkernel_geom::Surface::Cylinder(_))
            )
        })
        .unwrap();
    let skin = extract_sheet(&solid, &[face]).unwrap();
    for d in [2., 3.] {
        let layer = thicken_sheet(&skin, -d).unwrap();
        assert!(
            (mass_properties(&layer).unwrap().volume - 12. * std::f64::consts::PI).abs() < 1e-7
        );
        exchange(&layer);
    }
}
