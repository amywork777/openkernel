use openkernel_corpus::tiled_cube;
use openkernel_math::Vec3;
use openkernel_model::Probe;

#[test]
fn indexed_queries_match_single_queries_including_ties() {
    let body = tiled_cube(4).unwrap();
    let repeated = Probe::new(&body).unwrap();
    repeated.nearest(Vec3::ZERO);
    for p in [
        Vec3::ZERO,
        Vec3::new(0.5, 0.5, 0.5),
        Vec3::new(0.25, 0.75, 2.),
        Vec3::new(0.25, 0.4, -1.),
        Vec3::new(0.26, 0.73, -1.),
        Vec3::new(-body.res_linear(), 0.25, 1.),
        Vec3::new(2., 2., 2.),
    ] {
        assert_eq!(repeated.nearest(p), Probe::new(&body).unwrap().nearest(p));
        for d in [Vec3::X, -Vec3::Z, Vec3::Z, Vec3::new(-1., -1., -1.)] {
            assert_eq!(repeated.ray(p, d), Probe::new(&body).unwrap().ray(p, d));
        }
    }
}
