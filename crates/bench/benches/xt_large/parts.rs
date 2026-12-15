//! Independent bodies in a single transmit. Each has its own node IDs.
use openkernel_bench::Samples;
use openkernel_math::{Frame, Vec3};
use openkernel_model::block;
use openkernel_topo::{compare, Body};
use openkernel_xt::{read_text, write_text};
use std::hint::black_box;

pub fn run(n: usize) {
    assert!((2..=100_000).contains(&n));
    let parts: Vec<_> = (0..n)
        .map(|i| {
            let origin = Vec3::new((i % 100) as f64, (i / 100) as f64, 0.);
            block(&Frame::at(origin), 0.4, 0.3, 0.2).unwrap()
        })
        .collect();
    let refs: Vec<_> = parts.iter().collect();
    let file = write_text(&refs, &Default::default()).unwrap();
    let verify = |decoded: &[Body]| {
        assert_eq!(parts.len(), decoded.len());
        for (original, loaded) in parts.iter().zip(decoded) {
            compare(original, loaded).unwrap();
        }
    };
    verify(&read_text(&file).unwrap());
    println!("blocks {n} bytes {}", file.len());
    let mut load = Samples::default();
    for _ in 0..7 {
        let bodies = load.time(|| read_text(black_box(&file)).unwrap());
        verify(&bodies);
    }
    load.report("load", n as f64, "blocks");
}
