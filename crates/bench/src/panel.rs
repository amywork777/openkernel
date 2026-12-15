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
