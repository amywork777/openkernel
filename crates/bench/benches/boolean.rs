//! Boolean throughput: small exact cases, a contoured case, a small tool
//! against a body with many faces, and a run of holes drilled one by one.
use openkernel_bench::Samples;
use openkernel_corpus::tiled_cube;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, boolean_many, cylinder, mass_properties, sphere, Body, BooleanOp,
    BooleanOptions,
};
use std::f64::consts::PI;
use std::hint::black_box;

fn at(x: f64, y: f64, z: f64) -> Frame {
    Frame::at(Vec3::new(x, y, z))
}

/// Times one operation and checks the volume of its result.
fn run(task: &str, a: &Body, b: &Body, op: BooleanOp, options: &BooleanOptions, volume: f64) {
    let mut samples = Samples::default();
    let faces = (a.census().faces + b.census().faces) as f64;
    for _ in 0..9 {
        let body = samples
            .time(|| boolean(black_box(a), black_box(b), op, options))
            .unwrap_or_else(|e| panic!("{task}: {e}"));
        let found = mass_properties(&body).unwrap().volume;
        assert!(
            (found - volume).abs() < 1e-8 * volume.max(1.0),
            "{task}: {found}"
        );
    }
    samples.report(task, faces, "input faces");
}

fn main() {
    let checked = BooleanOptions::default();
    let unchecked = BooleanOptions {
        check: false,
        ..BooleanOptions::default()
    };

    // Planar: two blocks overlapping at a corner.
    let a = block(&at(0.0, 0.0, 0.0), 2.0, 2.0, 2.0).unwrap();
    let b = block(&at(1.0, 1.0, 1.0), 2.0, 2.0, 2.0).unwrap();
    run("unite blocks", &a, &b, BooleanOp::Unite, &checked, 15.0);
    run(
        "unite blocks, unchecked",
        &a,
        &b,
        BooleanOp::Unite,
        &unchecked,
        15.0,
    );

    // A hole drilled through a plate.
    let plate = block(&at(0.0, 0.0, 0.0), 4.0, 4.0, 1.0).unwrap();
    let drill = cylinder(&at(0.5, 0.25, -1.0), 0.5, 3.0).unwrap();
    let drilled = 16.0 - PI * 0.25;
    run(
        "drill plate",
        &plate,
        &drill,
        BooleanOp::Subtract,
        &checked,
        drilled,
    );

    // Two spheres: a lens.
    let s = sphere(&at(0.0, 0.0, 0.0), 1.0).unwrap();
    let t = sphere(&at(1.0, 0.0, 0.0), 1.0).unwrap();
    let lens = 2.0 * PI * 0.25 * 2.5 / 3.0;
    run(
        "intersect spheres",
        &s,
        &t,
        BooleanOp::Intersect,
        &checked,
        lens,
    );

    // Crossed cylinders: the edges are contoured intersection curves.
    let fat = cylinder(&at(0.0, 0.0, -2.0), 1.0, 4.0).unwrap();
    let frame = Frame::new(Vec3::new(-2.0, 0.0, 0.0), Vec3::X, Vec3::Y).unwrap();
    let thin = cylinder(&frame, 0.5, 4.0).unwrap();
    let shared = 1.520_039_988_172_9;
    run(
        "intersect crossed cylinders",
        &fat,
        &thin,
        BooleanOp::Intersect,
        &checked,
        shared,
    );

    // A small tool against a body with many faces.
    for n in [16, 32, 64, 96] {
        let cube = tiled_cube(n).unwrap();
        let size = mass_properties(&cube).unwrap().volume.cbrt();
        // A bar through the cube, off the grid lines, a quarter as wide.
        let width = 0.25 * size + 0.013;
        let middle = 0.5 * size + 0.007;
        let bar = block(&at(middle, middle, -1.0), width, width, size + 2.0).unwrap();
        let volume = size.powi(3) - width * width * size;
        let task = format!("bar through {} faces", cube.census().faces);
        run(&task, &cube, &bar, BooleanOp::Subtract, &unchecked, volume);
    }

    // Holes drilled one after another: the body grows with each.
    for holes in [4, 8] {
        let mut samples = Samples::default();
        let side = holes as f64;
        for _ in 0..5 {
            let mut body = block(&at(0.5 * side, 0.5 * side, 0.0), side, side, 1.0).unwrap();
            samples.time(|| {
                for i in 0..holes {
                    for j in 0..holes {
                        let tool =
                            cylinder(&at(i as f64 + 0.5, j as f64 + 0.5, -1.0), 0.3, 3.0).unwrap();
                        body = boolean(&body, &tool, BooleanOp::Subtract, &unchecked).unwrap();
                    }
                }
            });
            let volume = mass_properties(&body).unwrap().volume;
            let expected = side * side - (holes * holes) as f64 * PI * 0.09;
            assert!((volume - expected).abs() < 1e-8 * expected);
        }
        let count = (holes * holes) as f64;
        samples.report(&format!("drill {count} holes in turn"), count, "holes");
        let mut batch = Samples::default();
        for _ in 0..5 {
            let stock = block(&at(0.5 * side, 0.5 * side, 0.), side, side, 1.).unwrap();
            let body = batch.time(|| {
                let mut tools = Vec::with_capacity(holes * holes);
                for i in 0..holes {
                    for j in 0..holes {
                        tools.push(
                            cylinder(&at(i as f64 + 0.5, j as f64 + 0.5, -1.), 0.3, 3.).unwrap(),
                        );
                    }
                }
                boolean_many(&stock, &tools, BooleanOp::Subtract, &unchecked).unwrap()
            });
            let expected = side * side - count * PI * 0.09;
            assert!((mass_properties(&body).unwrap().volume - expected).abs() < 1e-8 * expected);
        }
        batch.report(&format!("drill {count} holes together"), count, "holes");
    }
}
