//! Repeated queries on one body. Measure preparation separately.
use openkernel_bench::Samples;
use openkernel_corpus::tiled_cube;
use openkernel_math::Vec3;
use openkernel_model::Probe;
use std::hint::black_box;

fn main() {
    let points: Vec<_> = (0..128)
        .map(|i| {
            Vec3::new(
                (i as f64 + 0.25) / 128.,
                ((i * 79 % 128) as f64 + 0.75) / 128.,
                2.,
            )
        })
        .collect();
    for n in [1, 16, 64] {
        let cube = tiled_cube(n).unwrap();
        let mut build = Samples::default();
        let mut reuse = Samples::default();
        let mut rays = Samples::default();
        let mut nearest = Samples::default();
        let probe = Probe::new(&cube).unwrap();
        let shoot = || {
            points
                .iter()
                .map(|&p| probe.ray(black_box(p), -Vec3::Z).unwrap())
                .collect::<Vec<_>>()
        };
        let project = || {
            points
                .iter()
                .map(|&p| probe.nearest(black_box(p)))
                .collect::<Vec<_>>()
        };
        let check = |hits: Vec<Vec<openkernel_model::RayHit>>,
                     feet: Vec<openkernel_model::Nearest>| {
            for ((&p, hits), foot) in points.iter().zip(hits).zip(feet) {
                assert_eq!(hits.len(), 2);
                assert_eq!(hits[0].point, p - Vec3::Z);
                assert_eq!(hits[1].point, p - Vec3::Z * 2.);
                assert_eq!(foot.point, hits[0].point);
                assert_eq!(foot.distance, 1.);
            }
        };
        check(shoot(), project());
        for _ in 0..7 {
            let cold = build.time(|| Probe::new(&cube).unwrap());
            let first = cold.ray(points[0], -Vec3::Z).unwrap();
            let second = reuse.time(|| cold.ray(points[0], -Vec3::Z).unwrap());
            assert_eq!(first, second);
            drop(cold);
            check(rays.time(shoot), nearest.time(project));
        }
        let label = format!("{} faces", 6 * n * n);
        build.report(&format!("{label} prepare"), 1., "bodies");
        reuse.report(&format!("{label} second ray"), 1., "rays");
        rays.report(&format!("{label} ray"), points.len() as f64, "rays");
        nearest.report(&format!("{label} nearest"), points.len() as f64, "points");
    }
}
