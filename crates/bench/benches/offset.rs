//! Offsetting and hollowing: bodies whose faces all move, with sharp and
//! with smooth edges, and the boolean that cuts a cavity.
use openkernel_bench::Samples;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, boolean, cylinder, hollow, mass_properties, offset_body, Body, BooleanOp,
    BooleanOptions,
};
use std::hint::black_box;

fn time(task: &str, units: f64, mut work: impl FnMut() -> Body, volume: f64) {
    let mut samples = Samples::default();
    for n in 0..10 {
        let result = if n == 0 {
            work()
        } else {
            samples.time(&mut work)
        };
        let found = mass_properties(&result).unwrap().volume;
        assert!((found - volume).abs() < 1e-7 * volume, "{task}: {found}");
    }
    samples.report(task, units, "faces");
}

fn main() {
    let pi = std::f64::consts::PI;
    let brick = block(&Frame::world(), 6.0, 8.0, 10.0).unwrap();
    let edges: Vec<_> = brick.edges().collect();
    let rounded = blend_edges(&brick, &edges, 1.0).unwrap();
    let grown = |r: f64| 192.0 + 208.0 * r + 18.0 * pi * r * r + 4.0 * pi * r * r * r / 3.0;

    time(
        "offset block, 6 faces",
        6.0,
        || offset_body(black_box(&brick), 0.5).unwrap(),
        7.0 * 9.0 * 11.0,
    );
    time(
        "offset rounded block, 26 faces",
        26.0,
        || offset_body(black_box(&rounded), 0.5).unwrap(),
        grown(1.5),
    );

    // Many vertices on one body: the apothem and both end planes
    // move by the same offset. The expected volume is independent of
    // the topology walk used to find incident faces.
    for n in [256, 1024, 2048] {
        let step = 2. * pi / n as f64;
        let points = (0..n)
            .map(|i| {
                let (s, c) = (step * i as f64).sin_cos();
                Vec3::new(10. * c, 10. * s, 0.)
            })
            .collect::<Vec<_>>();
        let section = openkernel_model::Profile::polygon(Vec3::Z, &points).unwrap();
        let prism = openkernel_model::extrude(&section, Vec3::Z * 4.).unwrap();
        let apothem = 10. * (step / 2.).cos() + 0.1;
        time(
            &format!("offset prism, {n} sides"),
            (n + 2) as f64,
            || offset_body(black_box(&prism), 0.1).unwrap(),
            4.2 * n as f64 * apothem.powi(2) * (step / 2.).tan(),
        );
    }

    // A plate with a grid of holes.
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
    let faces = plate.census().faces as f64;
    let d = 0.1;
    time(
        &format!("offset plate with 36 holes, {faces} faces"),
        faces,
        || offset_body(black_box(&plate), d).unwrap(),
        ((side + 2.0 * d).powi(2) - 36.0 * pi * (0.3 - d).powi(2)) * (1.0 + 2.0 * d),
    );

    time(
        "hollow block, closed, 6 faces",
        6.0,
        || hollow(black_box(&brick), 0.5, &[]).unwrap(),
        480.0 - 5.0 * 7.0 * 9.0,
    );
    let top = brick.faces().next().unwrap();
    let opened = hollow(&brick, 0.5, &[top]).unwrap();
    let volume = mass_properties(&opened).unwrap().volume;
    time(
        "hollow block, one face open, 6 faces",
        6.0,
        || hollow(black_box(&brick), 0.5, &[top]).unwrap(),
        volume,
    );
    time(
        "hollow rounded block, closed, 26 faces",
        26.0,
        || hollow(black_box(&rounded), 0.5, &[]).unwrap(),
        grown(1.0) - grown(0.5),
    );
}
