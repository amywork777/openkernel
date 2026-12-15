//! Exercise a dense rational surface attached to a solid, independently of
//! the many-face and many-occurrence cases. Check every decoded control.
use openkernel_bench::{panel::panel, Samples};
use openkernel_geom::{NurbsSurface, Surface};
use openkernel_topo::Body;
use openkernel_xt::{read_text, write_text};
use std::hint::black_box;

fn surface(b: &Body) -> &NurbsSurface {
    b.surfaces()
        .find_map(|s| match b.surface(s).def.as_basic()? {
            Surface::Nurbs(s) => Some(s),
            _ => None,
        })
        .unwrap()
}
pub fn run(n: usize) {
    let attached = std::env::var_os("XT_CONSTRUCTION").is_none();
    let b = panel(n, attached);
    let source = surface(&b);
    let options = Default::default();
    let text = write_text(&[&b], &options).unwrap();
    let check = |result: Vec<Body>| {
        assert_eq!(result.len(), 1);
        let part = &result[0];
        openkernel_topo::compare(&b, part).unwrap();
        let net = surface(part);
        assert_eq!(net.counts(), source.counts());
        assert_eq!(net.weights(), source.weights());
        assert_eq!(net.u_knots(), source.u_knots());
        assert_eq!(net.v_knots(), source.v_knots());
        assert!(net
            .points()
            .iter()
            .zip(source.points())
            .all(|(a, b)| a.distance(*b) < 1e-12));
    };
    check(read_text(&text).unwrap());
    let mut cold = Samples::default();
    let mut checker = Samples::default();
    let mut save = Samples::default();
    let mut load = Samples::default();
    for _ in 0..7 {
        // Construction stays outside the timer. Do not clone the source
        // body, as it can share populated projection caches.
        let fresh = panel(n, attached);
        let faults = cold.time(|| openkernel_topo::check(black_box(&fresh)));
        assert!(faults.is_empty());
        drop(fresh);
        let faults = checker.time(|| openkernel_topo::check(black_box(&b)));
        assert!(faults.is_empty());
        let file = save.time(|| write_text(&[black_box(&b)], &options).unwrap());
        assert_eq!(file.as_bytes(), text.as_bytes());
        check(load.time(|| read_text(black_box(&file)).unwrap()));
    }
    println!(
        "rational patch attached={attached} {:?} poles {} bytes",
        source.counts(),
        text.len()
    );
    let mib = text.len() as f64 / 1048576.;
    cold.report("first check", 1., "bodies");
    checker.report("repeat check", 1., "bodies");
    save.report("save", mib, "MiB");
    load.report("load", mib, "MiB");
}
