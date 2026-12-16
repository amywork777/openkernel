use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::Vec3;

#[test]
fn prepared_rational_partials_are_stable_on_translated_narrow_strips() {
    let direction = || NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let points: Vec<_> = (0..3)
        .flat_map(|i| {
            (0..3).map(move |j| {
                Vec3::new(
                    i as f64 * 2f64.powi(-25),
                    j as f64 * 0.25,
                    (i * j) as f64 * 2f64.powi(-27),
                )
            })
        })
        .collect();
    let weights: Vec<_> = (0..9).map(|i| 0.5 + (i % 4) as f64 * 0.25).collect();
    let local = NurbsSurface::new(
        direction(),
        direction(),
        points.clone(),
        Some(weights.clone()),
    )
    .unwrap();
    let offset = Vec3::new(32., -64., 128.);
    let translated = NurbsSurface::new(
        direction(),
        direction(),
        points.iter().map(|p| *p + offset).collect(),
        Some(weights),
    )
    .unwrap();
    for along in [false, true] {
        for j in 0..=12 {
            let at = j as f64 / 12.;
            let reference = local.iso_derivatives(along, at);
            let shifted = translated.iso_derivatives(along, at);
            for i in 0..=32 {
                let a = reference(i as f64 / 32.);
                let b = shifted(i as f64 / 32.);
                assert!(a.du.distance(b.du) < 1e-12 * a.du.norm());
                assert!(a.dv.distance(b.dv) < 1e-12 * a.dv.norm());
                assert!((a.point + offset).distance(b.point) < 1e-12);
            }
        }
    }
}
