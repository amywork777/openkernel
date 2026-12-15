#[path = "xt_large/instances.rs"]
mod instances;
#[path = "xt_large/net.rs"]
mod net;
#[path = "xt_large/parts.rs"]
mod parts;
use openkernel_bench::Samples;
use openkernel_corpus::tiled_cube;
use openkernel_topo::compare;
use openkernel_xt::{read_text, write_text, WriteOptions};
use std::hint::black_box;

fn main() {
    if let Ok(s) = std::env::var("XT_PARTS") {
        return parts::run(s.parse().expect("numeric part count"));
    }
    if let Ok(s) = std::env::var("XT_SPANS") {
        return net::run(s.parse().expect("numeric spline span count"));
    }
    if let Ok(s) = std::env::var("XT_INSTANCES") {
        return instances::run(s.parse().expect("numeric instance count"));
    }
    let n = std::env::var("XT_GRID").map_or(32, |s| s.parse().expect("numeric grid size"));
    let body = tiled_cube(n).unwrap();
    let options = WriteOptions::default();
    let text = write_text(&[&body], &options).unwrap();
    let verify = |b: &[openkernel_topo::Body]| {
        assert_eq!(b.len(), 1);
        compare(&body, &b[0]).unwrap();
    };
    verify(&read_text(&text).unwrap());
    println!(
        "grid {n} faces {} bytes {}",
        body.census().faces,
        text.len()
    );
    let mut save = Samples::default();
    let mib = text.len() as f64 / 1048576.;
    // Keep validation and the timed workload identical when comparing
    // whole-process CPU counters on hosts with noisy elapsed times.
    if let Ok(count) = std::env::var("XT_WRITES") {
        let count: usize = count.parse().expect("numeric write count");
        assert!(count >= 5);
        for _ in 0..count {
            let out = save.time(|| write_text(&[black_box(&body)], &options).unwrap());
            assert_eq!(out.as_bytes(), text.as_bytes());
        }
        save.report("save", mib, "MiB");
        return;
    }
    let mut load = Samples::default();
    let mut both = Samples::default();
    for _ in 0..7 {
        let out = save.time(|| write_text(&[black_box(&body)], &options).unwrap());
        assert_eq!(out.as_bytes(), text.as_bytes());
        let decoded = load.time(|| read_text(black_box(&text)).unwrap());
        verify(&decoded);
        let decoded =
            both.time(|| read_text(&write_text(&[black_box(&body)], &options).unwrap()).unwrap());
        verify(&decoded);
    }
    save.report("save", mib, "MiB");
    load.report("load", mib, "MiB");
    both.report("round trip", 1., "models");
}
