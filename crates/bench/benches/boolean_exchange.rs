//! Timed production pipeline. Each XT part array contains 256 operand
//! pairs. Validate inputs, outputs and closed-form mass outside timers.
use openkernel_bench::Samples;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean, mass_properties, sphere,
    BooleanOp::{self, *},
};
use openkernel_topo::{compare, Body};
use openkernel_xt::{read_text, write_text};
use std::{f64::consts::PI, hint::black_box};

const N: usize = 256;

fn fixtures(round: bool) -> (Vec<Body>, Vec<(BooleanOp, f64, f64)>) {
    let mut inputs = Vec::with_capacity(2 * N);
    let mut expected = Vec::with_capacity(N);
    for i in 0..N {
        let p = Vec3::new((i % 16) as f64 * 6., (i / 16) as f64 * 6., 0.);
        let d = 0.5 + i as f64 / N as f64;
        // Equal solids expose equal surface areas inside one another,
        // so the difference has the same area as a single operand.
        let (volume, area, common, boundary) = if round {
            for origin in [p, p + Vec3::Z * d] {
                inputs.push(sphere(&Frame::at(origin), 1.).unwrap());
            }
            (
                4. * PI / 3.,
                4. * PI,
                PI * (4. + d) * (2. - d).powi(2) / 12.,
                2. * PI * (2. - d),
            )
        } else {
            let delta = Vec3::new(d, 0.375 + 0.5 * d, 1.75 - 0.75 * d);
            for origin in [p, p + delta] {
                inputs.push(block(&Frame::at(origin), 2., 2., 2.).unwrap());
            }
            let [x, y, z] = [delta.x, delta.y, delta.z].map(|t| 2. - t);
            (8., 24., x * y * z, 2. * (x * y + y * z + x * z))
        };
        expected.push(match i % 3 {
            0 => (Intersect, common, boundary),
            1 => (Unite, 2. * volume - common, 2. * area - boundary),
            _ => (Subtract, volume - common, area),
        });
    }
    (inputs, expected)
}
fn run(round: bool) {
    let (inputs, expected) = fixtures(round);
    let options = Default::default();
    let source = write_text(&inputs.iter().collect::<Vec<_>>(), &options).unwrap();
    let mut load = Samples::default();
    let mut compute = Samples::default();
    let mut save = Samples::default();
    let mut output_bytes = 0;
    for pass in 0..8 {
        let read = || read_text(black_box(&source)).unwrap();
        let decoded = if pass == 0 { read() } else { load.time(read) };
        assert_eq!(decoded.len(), 2 * N);
        let solve = || {
            black_box(&decoded)
                .chunks_exact(2)
                .zip(&expected)
                .enumerate()
                .map(|(i, (pair, &(op, _, _)))| {
                    boolean(&pair[0], &pair[1], op, &Default::default())
                        .unwrap_or_else(|e| panic!("pair {i} {op:?}: {e}"))
                })
                .collect::<Vec<_>>()
        };
        let results = if pass == 0 {
            solve()
        } else {
            compute.time(solve)
        };
        let refs = results.iter().collect::<Vec<_>>();
        let write = || write_text(black_box(&refs), &options).unwrap();
        let text = if pass == 0 { write() } else { save.time(write) };
        output_bytes = text.len();
        let copy = read_text(&text).unwrap();
        assert_eq!(copy.len(), N);
        for (a, b) in inputs.iter().zip(&decoded).chain(results.iter().zip(&copy)) {
            compare(a, b).unwrap();
        }
        for (i, (body, &(op, v, a))) in copy.iter().zip(&expected).enumerate() {
            let props = mass_properties(body).unwrap();
            assert!(
                (props.volume - v).abs() < 1e-7 && (props.area - a).abs() < 1e-7,
                "pair {i} {op:?} expected {v} {a} got {props:?}"
            );
        }
    }
    let name = if round { "spheres" } else { "blocks" };
    println!(
        "{name} {N} pairs {} input bytes {output_bytes} output bytes",
        source.len()
    );
    load.report("XT load", N as f64, "pairs");
    compute.report("boolean", N as f64, "operations");
    save.report("XT save", N as f64, "results");
}
fn main() {
    run(false);
    run(true);
}
