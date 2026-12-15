//! A rational free-form panel with straight boundaries.
use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_topo::{Body, Sense};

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
pub fn panel(n: usize, attached: bool) -> Body {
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

/// A curved panel cropped inside its support, optionally with a display
/// aperture. Separable weights keep constant-u and constant-v curves in
/// vertical planes, so all eight walls meet their roof edges exactly.
pub fn trimmed_panel(n: usize, window: bool) -> Body {
    use openkernel_geom::Curve;
    use openkernel_model::{block, subtract};
    assert!((4..=1024).contains(&n));
    let u = direction(3, n);
    let v = direction(2, n);
    let mut points = Vec::new();
    let mut weights = Vec::new();
    let ys = coordinates(&v);
    for x in coordinates(&u) {
        for &y in &ys {
            points.push(Vec3::new(x, y, 0.08 + 0.25 * (1. - x * x) * (1. - y * y)));
            weights.push((1. + 0.125 * x) * (1. + 0.1 * y));
        }
    }
    let net = NurbsSurface::new(u, v, points, Some(weights)).unwrap();
    let uv = |u: f64, v: f64| net.point(u * n as f64, v * n as f64);
    let stock = |lo: f64, hi: f64, z: f64, h: f64| {
        let (a, b) = (uv(lo, lo), uv(hi, hi));
        let frame = Frame::at(Vec3::new(0.5 * (a.x + b.x), 0.5 * (a.y + b.y), z));
        block(&frame, b.x - a.x, b.y - a.y, h).unwrap()
    };
    let mut b = stock(0.05, 0.95, 0., 0.08);
    if window {
        b = subtract(&b, &stock(0.32, 0.68, -0.01, 0.5)).unwrap();
    }
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let params = |p: Vec3| {
        let pick = |x: f64, is_u: bool| {
            [0.05, 0.32, 0.68, 0.95]
                .into_iter()
                .find(|&t| {
                    let q = uv(t, t);
                    (x - if is_u { q.x } else { q.y }).abs() < 1e-10
                })
                .unwrap()
                * n as f64
        };
        [pick(p.x, true), pick(p.y, false)]
    };
    for vertex in b.vertices().collect::<Vec<_>>() {
        let p = b.position(vertex);
        if p.z > 0.04 {
            let [u, v] = params(p);
            b.set_point_position(b.vertex(vertex).point, net.point(u, v));
        }
    }
    for e in b.edges().collect::<Vec<_>>() {
        let [a, c] = b.edge_ends(e).unwrap().map(|i| b.position(i));
        if a.z < 0.04 || c.z < 0.04 {
            continue;
        }
        let ([u, v], [s, t]) = (params(a), params(c));
        let curve = net.iso_curve(v == t, if v == t { v } else { u }).unwrap();
        let sense = if s > u || t > v {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let id = b.add_curve(Curve::Nurbs(curve), sense);
        b.set_edge_curve(e, Some(id));
    }
    let s = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(top, Some(s), Sense::Positive);
    assert!(
        openkernel_topo::check(&b).is_empty(),
        "{:?}",
        openkernel_topo::check(&b)
    );
    b
}
