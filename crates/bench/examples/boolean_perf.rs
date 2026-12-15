//! Create paired AP214 fixtures, then time only operations on reloaded bodies.
use openkernel_corpus::tiled_cube;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, cylinder, mass_properties, sphere, tessellate, Body, BooleanOp, FacetOptions,
};
use openkernel_step as step;
use std::{env, f64::consts::PI, fs, hint::black_box, path::Path, time::Instant};

fn fixture(case: &str) -> (Body, Body, BooleanOp, f64) {
    let at = |x, y, z| Frame::at(Vec3::new(x, y, z));
    let origin = Frame::world();
    match case {
        "union" => (
            block(&origin, 2., 2., 2.).unwrap(),
            block(&at(1., 1., 1.), 2., 2., 2.).unwrap(),
            BooleanOp::Unite,
            15.,
        ),
        "bore" => (
            block(&origin, 4., 4., 1.).unwrap(),
            cylinder(&at(0.5, 0.25, -1.), 0.5, 3.).unwrap(),
            BooleanOp::Subtract,
            16. - PI * 0.25,
        ),
        "lens" => (
            sphere(&origin, 1.).unwrap(),
            sphere(&at(1., 0., 0.), 1.).unwrap(),
            BooleanOp::Intersect,
            5. * PI / 12.,
        ),
        grid => (
            tiled_cube(grid.parse().unwrap()).unwrap(),
            block(&at(0.507, 0.507, -1.), 0.263, 0.263, 3.).unwrap(),
            BooleanOp::Subtract,
            1. - 0.263 * 0.263,
        ),
    }
}

fn properties(b: &Body) -> [f64; 5] {
    assert!(openkernel_topo::check(b).is_empty());
    let m = mass_properties(b).unwrap();
    [m.volume, m.area, m.centre.x, m.centre.y, m.centre.z]
}

fn verify(b: &Body, expected: [f64; 5]) {
    for (a, e) in properties(b).into_iter().zip(expected) {
        assert!((a - e).abs() < 1e-8);
    }
}

fn reload(b: &Body, dir: &Path, name: &str) -> Body {
    let text = step::write_text(b, step::Schema::Ap214).unwrap();
    fs::write(dir.join(name), &text).unwrap();
    let mut parts = step::read_text(&text).unwrap();
    assert_eq!(parts.len(), 1);
    let part = parts.pop().unwrap();
    let expected = properties(b);
    verify(&part, expected);
    let [v, a, x, y, z] = expected;
    println!("{name} {v} {a} {x} {y} {z}");
    part
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let dir = Path::new(&args[2]);
    let (a, b, op, volume) = fixture(&args[1]);
    let a = reload(&a, dir, "a.step");
    let b = reload(&b, dir, "b.step");
    let apply = || boolean(&a, &b, op, &Default::default()).unwrap();
    let warm = apply();
    let expected = properties(&warm);
    assert!((expected[0] - volume).abs() < 1e-8);
    let body = reload(&warm, dir, "result.step");
    println!("faces {}", body.census().faces);
    for _ in 0..5 {
        let start = Instant::now();
        let result = black_box(apply());
        let ns = start.elapsed().as_nanos();
        verify(&result, expected);
        println!("boolean {ns}");
    }
    let opts = FacetOptions::new(0.0005, 0.2);
    for i in 0..6 {
        let start = Instant::now();
        let mesh = black_box(tessellate(&body, &opts).unwrap());
        let ns = start.elapsed().as_nanos();
        assert!(mesh.is_closed() && (mesh.volume() / volume - 1.).abs() < 0.01);
        if i > 0 {
            println!("mesh {ns} {}", mesh.triangles.len());
        }
    }
}
