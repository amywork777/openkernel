//! Offset and hollow a rolled block and a turned blank. Geometry setup,
//! mass and topology validation are outside both timers.
use openkernel_bench::Samples;
use openkernel_corpus::{
    rounded::{parallel_box, parallel_wall},
    turned::rounded_cup,
};
use openkernel_geom::Surface;
use openkernel_math::Frame;
use openkernel_model::{blend_edges, cylinder, hollow, mass_properties, offset_body};
use openkernel_topo::{check, compare, Body};
use std::hint::black_box;

fn run(
    label: &str,
    input: &Body,
    reference: &Body,
    volume: f64,
    area: f64,
    solve: impl Fn(&Body) -> Body,
) {
    let mut times = Samples::default();
    let mut exchange = Samples::default();
    let expected = mass_properties(reference).unwrap().centre;
    let faces = reference.census().faces;
    for i in 0..8 {
        let work = || solve(black_box(input));
        let result = if i == 0 { work() } else { times.time(work) };
        assert_eq!(result.census().faces, faces);
        assert_eq!(result.census().regions, reference.census().regions);
        assert!(check(&result).is_empty());
        let save_load = || {
            let text =
                openkernel_xt::write_text(&[black_box(&result)], &Default::default()).unwrap();
            let b = openkernel_xt::read_text(&text).unwrap().remove(0);
            (text, b)
        };
        let (_, b) = if i == 0 {
            save_load()
        } else {
            exchange.time(save_load)
        };
        compare(&result, &b).unwrap();
        let m = mass_properties(&b).unwrap();
        assert!(
            (m.volume - volume).abs() < 1e-7 && (m.area - area).abs() < 1e-7,
            "{m:?}"
        );
        assert!(m.centre.distance(expected) < 1e-7, "{m:?}");
    }
    println!(
        "{label}, {} input and {faces} result faces",
        input.census().faces
    );
    times.report("solve", 1., "bodies");
    exchange.report("XT save and load", 1., "bodies");
}

fn main() {
    let block = parallel_box(1.).body;
    for (label, d) in [("expand", 0.25), ("contract", -0.5)] {
        let target = parallel_box(1. + d);
        run(
            label,
            &block,
            &target.body,
            target.volume,
            target.area,
            |b| offset_body(b, d).unwrap(),
        );
    }
    for (label, inner) in [("closed wall 0.5", 0.5), ("closed wall 0.0001", 0.9999)] {
        let target = parallel_wall(1., inner);
        run(
            label,
            &block,
            &target.body,
            target.volume,
            target.area,
            |b| hollow(b, 1. - inner, &[]).unwrap(),
        );
    }
    let blank = cylinder(&Frame::world(), 4., 5.).unwrap();
    let edge = blank
        .edges()
        .find(|&e| blank.edge_curve(e).unwrap().0.point(0.).z.abs() < 1e-10)
        .unwrap();
    let base = blend_edges(&blank, &[edge], 1.5).unwrap();
    let top = base.faces().find(|&f| {
        matches!(base.surface(base.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p)) if (p.point.z-5.).abs()<1e-10)
    }).unwrap();
    let cup = rounded_cup();
    run("open cup", &base, &cup.body, cup.volume, cup.area, |b| {
        hollow(b, 1., &[top]).unwrap()
    });
}
