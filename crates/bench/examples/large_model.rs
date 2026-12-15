//! One operation per process for crates/bench/peak_memory.py.
use openkernel_corpus::tiled_cube;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{mass_properties, subtract, tessellate, Body, FacetOptions};
use openkernel_step as step;
use openkernel_xt as xt;
use std::{env, fs, hint::black_box, time::Instant};

fn time<T>(operation: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let result = black_box(operation());
    println!("{}", start.elapsed().as_nanos());
    result
}

fn check(b: &Body, n: usize) {
    assert_eq!(b.census().faces, 6 * n * n);
    assert!(openkernel_topo::check(b).is_empty());
    let m = mass_properties(b).unwrap();
    assert!((m.volume - 1.).abs() < 1e-8 && (m.area - 6.).abs() < 1e-8);
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let n = args[1].parse().unwrap();
    let task = args[2].as_str();
    let cube = || tiled_cube(n).unwrap();
    match task {
        "build" => check(&time(cube), n),
        "xt_read" | "step_read" => {
            let input = fs::read_to_string(&args[3]).unwrap();
            let parts = if task == "xt_read" {
                time(|| xt::read_text(&input).unwrap())
            } else {
                time(|| step::read_text(&input).unwrap())
            };
            assert_eq!(parts.len(), 1);
            check(&parts[0], n);
        }
        "xt_write" | "step_write" => {
            let b = cube();
            let output = if task == "xt_write" {
                time(|| xt::write_text(&[&b], &Default::default()).unwrap())
            } else {
                time(|| step::write_text(&b, step::Schema::Ap214).unwrap())
            };
            fs::write(&args[3], output).unwrap();
        }
        "mesh" => {
            let b = cube();
            let opts = FacetOptions::new(0.0005, 0.2);
            let mesh = time(|| tessellate(&b, &opts).unwrap());
            assert!(mesh.is_closed() && (mesh.volume() - 1.).abs() < 1e-8);
        }
        "cut" => {
            let b = cube();
            let at = Frame::at(Vec3::new(0.507, 0.507, -1.));
            let bar = openkernel_model::block(&at, 0.263, 0.263, 3.).unwrap();
            let cut = time(|| subtract(&b, &bar).unwrap());
            assert!(openkernel_topo::check(&cut).is_empty());
            assert!((mass_properties(&cut).unwrap().volume - (1. - 0.263 * 0.263)).abs() < 1e-8);
        }
        _ => panic!("unknown operation"),
    }
}
