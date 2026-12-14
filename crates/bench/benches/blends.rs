//! Rolling-ball cost for separated edges, coupled corners and a circular rim.
use openkernel_bench::Samples;
use openkernel_corpus::{rounded, turned};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, block, cylinder, mass_properties};
use openkernel_topo::{check, compare, Body, EdgeId};
use std::{f64::consts::PI, hint::black_box};

fn run(name: &str, b: &Body, edges: &[EdgeId], faces: usize, volume: f64, area: f64) {
    let mut times = Samples::default();
    let mut exchange = Samples::default();
    for n in 0..8 {
        let solve = || blend_edges(black_box(b), black_box(edges), 1.).unwrap();
        let result = if n == 0 { solve() } else { times.time(solve) };
        assert_eq!(result.census().faces, faces);
        assert!(check(&result).is_empty());
        let round_trip = || {
            let file =
                openkernel_xt::write_text(&[black_box(&result)], &Default::default()).unwrap();
            let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
            (file, copy)
        };
        let (_, copy) = if n == 0 {
            round_trip()
        } else {
            exchange.time(round_trip)
        };
        compare(&result, &copy).unwrap();
        let m = mass_properties(&copy).unwrap();
        assert!(
            (m.volume - volume).abs() < 1e-7 && (m.area - area).abs() < 1e-7,
            "{m:?}"
        );
    }
    println!("{name}, {} selected edges, {faces} faces", edges.len());
    times.report("blend", edges.len() as f64, "edges");
    exchange.report("XT save and load", 1., "bodies");
}
fn main() {
    let b = block(&Frame::world(), 6., 8., 10.).unwrap();
    let upright: Vec<_> = b
        .edges()
        .filter(|&e| {
            let [a, c] = b.edge_ends(e).unwrap();
            (b.position(c) - b.position(a)).cross(Vec3::Z).norm() < 1e-10
        })
        .collect();
    assert_eq!(upright.len(), 4);
    for n in [1, 4] {
        let removed = n as f64 * (1. - PI / 4.);
        run(
            "upright",
            &b,
            &upright[..n],
            6 + n,
            480. - 10. * removed,
            376. - 22. * removed,
        );
    }
    let expected = rounded::rounded_box();
    run(
        "all corners",
        &b,
        &b.edges().collect::<Vec<_>>(),
        26,
        expected.volume,
        expected.area,
    );
    let cyl = cylinder(&Frame::world(), 3., 4.).unwrap();
    let top = cyl
        .edges()
        .find(|&e| cyl.edge_curve(e).unwrap().0.point(0.).z > 2.)
        .unwrap();
    let expected = turned::rounded_rim();
    run("top rim", &cyl, &[top], 4, expected.volume, expected.area);
}
