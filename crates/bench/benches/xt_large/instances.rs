//! Large assembly with a shared definition and distinct transforms.
use openkernel_bench::Samples;
use openkernel_math::{tol, Frame, Transform, Vec3};
use openkernel_model::sphere;
use openkernel_topo::compare;
use openkernel_xt::{read_assembly, write_assembly, Assembly, Instance};
use std::hint::black_box;

pub fn run(n: u32) {
    assert!((1..=1_000_000).contains(&n));
    let part = sphere(&Frame::world(), 0.25).unwrap();
    let instances = (0..n)
        .map(|i| {
            let offset = Vec3::new(
                (i % 100) as f64,
                ((i / 100) % 100) as f64,
                (i / 10000) as f64,
            );
            Instance {
                id: i + 1,
                part: 0,
                transform: Some((n + i + 1, Transform::translation(offset))),
            }
        })
        .collect();
    let assembly = Assembly {
        size: tol::SIZE_BOX,
        resolution: tol::LINEAR,
        highest_id: n * 2,
        parts: vec![part],
        instances,
    };
    let file = write_assembly(&assembly).unwrap();
    let verify = |a: &Assembly| {
        assert_eq!(a.parts.len(), 1);
        compare(&assembly.parts[0], &a.parts[0]).unwrap();
        assert_eq!(a.instances, assembly.instances);
    };
    verify(&read_assembly(&file).unwrap());
    println!("instances {n} definitions 1 bytes {}", file.len());
    let mut save = Samples::default();
    let mut load = Samples::default();
    for _ in 0..7 {
        let out = save.time(|| write_assembly(black_box(&assembly)).unwrap());
        assert_eq!(file.as_bytes(), out.as_bytes());
        let result = load.time(|| read_assembly(black_box(&file)).unwrap());
        verify(&result);
    }
    save.report("save", n as f64, "instances");
    load.report("load", n as f64, "instances");
}
