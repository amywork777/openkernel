//! Isolate the body check also performed by the exchange APIs.
use openkernel_bench::Samples;
use openkernel_corpus::tiled_cube;
use openkernel_topo::check;
use std::hint::black_box;

fn main() {
    for n in [16, 32, 64] {
        let body = tiled_cube(n).unwrap();
        let faces = body.census().faces;
        assert_eq!(faces, 6 * n * n);
        assert!(check(&body).is_empty());
        let mut samples = Samples::default();
        for _ in 0..7 {
            let errors = samples.time(|| check(black_box(&body)));
            assert!(errors.is_empty(), "{errors:?}");
        }
        samples.report(&format!("check {faces} faces"), faces as f64, "faces");
    }
}
