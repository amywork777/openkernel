//! Independent test oracles. These do not time the production boolean API.
use openkernel_bench::Samples;
use openkernel_corpus::{
    boxes::{regularized, Operation::*},
    mesh::{measure_closed, triangulate},
    signed_volume, tiled_cube,
};
use openkernel_math::{Frame, Vec3};
use openkernel_model::block;
use std::hint::black_box;

fn main() {
    let grid = tiled_cube(32).unwrap();
    let a = block(&Frame::world(), 2., 2., 2.).unwrap();
    let b = block(&Frame::at(Vec3::new(1., 1., 1.)), 2., 2., 2.).unwrap();
    let mut cases = [
        (Union, 15., Samples::default()),
        (Difference, 7., Samples::default()),
        (Intersection, 1., Samples::default()),
    ];
    let mut tess = Samples::default();
    const N: usize = 100;
    for round in 0..8 {
        for (op, expected, samples) in &mut cases {
            let work = || {
                (0..N)
                    .map(|_| regularized(black_box(&a), black_box(&b), *op, 1e-8).unwrap())
                    .collect::<Vec<_>>()
            };
            let results = if round == 0 {
                work()
            } else {
                samples.time(work)
            };
            for parts in results {
                assert_eq!(parts.len(), 1);
                assert_eq!(signed_volume(&parts[0]).unwrap(), *expected);
            }
        }
        let work = || triangulate(black_box(&grid)).unwrap();
        let mesh = if round == 0 { work() } else { tess.time(work) };
        assert_eq!(mesh.triangles.len(), 12288);
        let stats = measure_closed(&mesh.points, &mesh.triangles).unwrap();
        assert_eq!(stats.area, 6.);
        assert_eq!(stats.euler, 2);
        assert!((stats.signed_volume - 1.).abs() < 1e-11);
    }
    for (op, _, mut samples) in cases {
        samples.report(&format!("oracle-{op:?}"), N as f64, "operations");
    }
    tess.report("oracle-planar", 12288., "triangles");
}
