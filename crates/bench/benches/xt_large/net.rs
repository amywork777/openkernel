//! Exercise a dense rational surface attached to a solid, independently of
//! the many-face and many-occurrence cases. Check every decoded control.
use openkernel_bench::Samples;
use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_topo::{Body, Sense};
use openkernel_xt::{read_text, write_text};
use std::hint::black_box;

fn direction(degree: usize, spans: usize) -> NurbsDirection {
    let values = (0..=spans).map(|i| i as f64).collect::<Vec<_>>();
    let mut mult = vec![1; values.len()];
    mult[0] = degree + 1;
    mult[spans] = degree + 1;
    NurbsDirection {
        degree,
        count: spans + degree,
        knots: KnotVector::from_distinct(&values, &mult).unwrap(),
    }
}

// Greville positions give the four straight boundary edges the original
// linear parameterisation, even with repeated end knots.
fn coordinates(d: &NurbsDirection) -> Vec<f64> {
    let knots = d.knots.as_slice();
    (0..d.count)
        .map(|i| {
            let mean = knots[i + 1..=i + d.degree].iter().sum::<f64>() / d.degree as f64;
            2. * mean / knots[d.count] - 1.
        })
        .collect()
}
fn panel(n: usize, attached: bool) -> Body {
    assert!((4..=1024).contains(&n));
    let u = direction(3, n);
    let v = direction(2, n);
    let mut points = Vec::with_capacity(u.count * v.count);
    let mut weights = Vec::with_capacity(points.capacity());
    let ys = coordinates(&v);
    for x in coordinates(&u) {
        for &y in &ys {
            let bump = (1. - x * x) * (1. - y * y);
            points.push(Vec3::new(x, y, 2. + 0.25 * bump));
            weights.push(1. + 0.125 * bump * (1. + x));
        }
    }
    let net = NurbsSurface::new(u, v, points, Some(weights)).unwrap();
    let mut b = openkernel_model::block(&Frame::world(), 2., 2., 2.).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let s = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    if attached {
        b.set_face_surface(top, Some(s), Sense::Positive);
    }
    b
}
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
