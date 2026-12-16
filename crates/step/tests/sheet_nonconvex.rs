mod sheet_checks;
use openkernel_math::{Transform, Vec3};
use openkernel_model::*;
use sheet_checks::exchange;
#[test]
fn inward_nonconvex_prisms_close_necks_and_remove_cavities() {
    let shapes = [
        (
            vec![(0., 0.), (4., 0.), (4., 1.), (1., 1.), (1., 4.), (0., 4.)],
            0.6,
            14.,
        ),
        (
            vec![
                (0., 0.),
                (5., 0.),
                (5., 4.),
                (4., 4.),
                (4., 1.),
                (1., 1.),
                (1., 4.),
                (0., 4.),
            ],
            0.6,
            22.,
        ),
        (
            vec![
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
            ],
            0.8,
            27.76,
        ),
    ];
    for (profile, d, expected) in shapes {
        let points: Vec<_> = profile
            .into_iter()
            .map(|(x, y)| Vec3::new(x, y, 0.))
            .collect();
        let solid = extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 2.).unwrap();
        let faces: Vec<_> = solid
            .faces()
            .filter(|&f| solid.face_normal(f, 0., 0.).unwrap().z.abs() < 0.5)
            .collect();
        let skin = extract_sheet(&solid, &faces).unwrap();
        let small_expected = match points.len() {
            6 => 3.12,
            8 => 4.72,
            12 => 4.12,
            _ => unreachable!(),
        };
        for (d, expected) in [(d, expected), (0.1, small_expected)] {
            for scale in [0.5, 1., 2.] {
                let pose = Transform::scaling(Vec3::ZERO, scale)
                    .unwrap()
                    .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.37).unwrap());
                let skin = copy_under(&skin, &pose);
                let thick = thicken_sheet(&skin, -d * scale).unwrap();
                let actual = mass_properties(&thick).unwrap().volume;
                assert!(
                    (actual - expected * scale.powi(3)).abs() < 1e-6,
                    "n={} d={d} scale={scale} actual={actual} expected={}",
                    points.len(),
                    expected * scale.powi(3)
                );
                exchange(&thick);
            }
        }
    }
}

#[test]
fn oblique_reentrant_profile_can_fill_completely() {
    let points: Vec<_> = [(0., 0.), (5., 0.), (4., 1.), (2., 1.), (1., 4.), (0., 3.)]
        .into_iter()
        .map(|(x, y)| Vec3::new(x, y, 0.))
        .collect();
    let solid = extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 2.).unwrap();
    let faces: Vec<_> = solid
        .faces()
        .filter(|&f| solid.face_normal(f, 0., 0.).unwrap().z.abs() < 0.5)
        .collect();
    let skin = extract_sheet(&solid, &faces).unwrap();
    let layer = thicken_sheet(&skin, -5.).unwrap();
    assert!((mass_properties(&layer).unwrap().volume - 17.).abs() < 1e-7);
    exchange(&layer);
}
