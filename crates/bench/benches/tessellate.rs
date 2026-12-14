//! Tessellation throughput on curved primitives, a body with many planar
//! faces, and a boolean result with holes.
use openkernel_bench::Samples;
use openkernel_corpus::tiled_cube;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, cylinder, sphere, tessellate, torus, Body, BooleanOp, BooleanOptions,
    FacetOptions,
};
use std::hint::black_box;

fn run(task: &str, body: &Body, chord: f64) {
    let options = FacetOptions::new(chord, 20.0_f64.to_radians());
    let mut samples = Samples::default();
    let mut triangles = 0;
    for _ in 0..7 {
        let mesh = samples
            .time(|| tessellate(black_box(body), &options))
            .unwrap();
        assert!(mesh.is_closed(), "{task}");
        triangles = mesh.triangles.len();
    }
    let task = format!("{task} chord {chord} {triangles} triangles");
    samples.report(&task, triangles as f64, "triangles");
}

fn main() {
    let world = Frame::world();
    let ball = sphere(&world, 1.0).unwrap();
    let ring = torus(&world, 2.0, 0.5).unwrap();
    for chord in [1e-2, 1e-3, 1e-4] {
        run("sphere", &ball, chord);
        run("torus", &ring, chord);
    }
    for n in [16, 64] {
        run(&format!("tiled cube {n}"), &tiled_cube(n).unwrap(), 1e-3);
    }
    // A plate with a grid of holes: planar faces with many inner loops.
    let side = 6.0;
    let mut plate = block(&Frame::at(Vec3::new(3.0, 3.0, 0.0)), side, side, 1.0).unwrap();
    let options = BooleanOptions::default();
    for i in 0..6 {
        for j in 0..6 {
            let at = Frame::at(Vec3::new(i as f64 + 0.5, j as f64 + 0.5, -1.0));
            let tool = cylinder(&at, 0.3, 3.0).unwrap();
            plate = boolean(&plate, &tool, BooleanOp::Subtract, &options).unwrap();
        }
    }
    for chord in [1e-2, 1e-3] {
        run("plate with 36 holes", &plate, chord);
    }
}
