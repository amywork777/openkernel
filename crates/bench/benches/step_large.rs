use openkernel_bench::Samples;
use openkernel_corpus::{signed_volume, tiled_cube};
use openkernel_step::{read_text, write_text, Schema};
use std::hint::black_box;

fn main() {
    let n = std::env::var("STEP_GRID").map_or(32, |s| s.parse().expect("numeric grid size"));
    let b = tiled_cube(n).unwrap();
    let text = write_text(&b, Schema::Ap214).unwrap();
    let verify = |parts: &[openkernel_topo::Body]| {
        assert_eq!(parts.len(), 1);
        let body = &parts[0];
        assert_eq!(b.census(), body.census());
        assert!((signed_volume(body).unwrap() - 1.).abs() < 1e-9);
    };
    verify(&read_text(&text).unwrap());
    println!("grid {n} faces {} bytes {}", b.census().faces, text.len());
    let mut save = Samples::default();
    let mut load = Samples::default();
    let mut both = Samples::default();
    for _ in 0..7 {
        let written = save.time(|| write_text(black_box(&b), Schema::Ap214).unwrap());
        assert_eq!(written.as_bytes(), text.as_bytes());
        let read = load.time(|| read_text(black_box(&text)).unwrap());
        verify(&read);
        let roundtrip =
            both.time(|| read_text(&write_text(black_box(&b), Schema::Ap214).unwrap()).unwrap());
        verify(&roundtrip);
    }
    let mib = text.len() as f64 / 1048576.;
    save.report("save", mib, "MiB");
    load.report("load", mib, "MiB");
    both.report("round trip", 1., "models");
}
