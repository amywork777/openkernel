//! Analytic reference for a block rounded on all twelve edges.
use crate::spherical::Expected;
use openkernel_geom::{Circle, Cylinder, Line, Plane, Sphere, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{
    Body, BodyKind, RegionId, Sense,
    Sense::{Negative as N, Positive as P},
};
use std::{collections::HashMap, f64::consts::PI};

const AXES: [Vec3; 3] = [Vec3::X, Vec3::Y, Vec3::Z];
type Key = (usize, usize);

fn direction(i: usize, k: usize) -> Vec3 {
    if i & (1 << k) == 0 {
        -AXES[k]
    } else {
        AXES[k]
    }
}

fn centre(i: usize) -> Vec3 {
    Vec3::Z * 5. + direction(i, 0) * 2. + direction(i, 1) * 3. + direction(i, 2) * 4.
}

/// A 6×8×10 block in the world frame with a radius of one on all
/// edges. Equivalently the unit parallel body of a 4×6×8 box.
pub fn rounded_box() -> Expected {
    parallel_box(1.)
}

/// The locus at positive distance `r` from the 4×6×8 box centred at (0,0,5).
/// Centres of the rounds stay fixed as their radii change.
pub fn parallel_box(r: f64) -> Expected {
    assert!(r.is_finite() && r > 0.);
    let mut body = Body::new(BodyKind::Solid);
    let region = body.add_region(true);
    skin(&mut body, region, r, P);
    Expected {
        body,
        volume: 4. * 6. * 8. + layer(0., r),
        area: area(r),
    }
}

/// Two concentric skins of a rounded block. The distance between the
/// skins is constant across planes, cylinders and spherical corners.
pub fn parallel_wall(outer: f64, inner: f64) -> Expected {
    assert!(outer.is_finite() && inner > 0. && outer > inner);
    let mut body = Body::new(BodyKind::Solid);
    let region = body.add_region(true);
    skin(&mut body, region, outer, P);
    skin(&mut body, region, inner, N);
    Expected {
        body,
        volume: layer(inner, outer),
        area: area(outer) + area(inner),
    }
}

fn area(r: f64) -> f64 {
    // Six rectangles, twelve quarter cylinders and eight octants.
    2. * (4. * 6. + 6. * 8. + 8. * 4.) + 2. * PI * r * (4. + 6. + 8.) + 4. * PI * r * r
}

fn layer(lo: f64, hi: f64) -> f64 {
    // Simpson's rule integrates this quadratic exactly and avoids
    // subtracting nearly equal volumes in a thin wall.
    (hi - lo) * (area(lo) + 4. * area((lo + hi) * 0.5) + area(hi)) / 6.
}

fn skin(body: &mut Body, region: RegionId, r: f64, sense: Sense) {
    let position = |(i, k): Key| centre(i) + r * direction(i, k);
    let empty = if sense == P {
        body.exterior()
    } else {
        body.add_region(false)
    };
    let outer = body.add_shell(empty);
    let inside = body.add_shell(region);
    let mut vertices = HashMap::new();
    for i in 0..8 {
        for k in 0..3 {
            let p = body.add_point(position((i, k)));
            vertices.insert((i, k), body.add_vertex(p));
        }
    }
    let mut edges = HashMap::new();
    let mut patch = |surface: Surface, normal: Vec3, mut keys: Vec<Key>| {
        let a = position(keys[0]);
        if (position(keys[1]) - a)
            .cross(position(keys[2]) - a)
            .dot(normal)
            * sense.sign()
            < 0.
        {
            keys.reverse();
        }
        let mut ring = vec![];
        for (&a, &b) in keys.iter().zip(keys.iter().cycle().skip(1)) {
            if let Some(&edge) = edges.get(&(b, a)) {
                ring.push((edge, N));
            } else {
                let curve = if a.0 == b.0 {
                    let x = direction(a.0, a.1);
                    let y = direction(b.0, b.1);
                    body.add_curve(Circle::new(centre(a.0), x.cross(y), x, r).unwrap(), P)
                } else {
                    body.add_curve(Line::through(position(a), position(b)).unwrap(), P)
                };
                let edge = body.add_edge(Some([vertices[&a], vertices[&b]]), Some(curve));
                edges.insert((a, b), edge);
                ring.push((edge, P));
            }
        }
        let support = body.add_surface(surface, P);
        let f = body.add_face(Some(support), sense, outer, inside);
        body.add_loop(f, &ring).unwrap();
    };
    for (k, &axis) in AXES.iter().enumerate() {
        let u = (k + 1) % 3;
        let v = (k + 2) % 3;
        for i in [0, 1 << k] {
            let normal = direction(i, k);
            let plane = Plane::new(position((i, k)), normal, AXES[u]).unwrap();
            let ring = [i, i ^ (1 << u), i ^ (1 << u) ^ (1 << v), i ^ (1 << v)].map(|j| (j, k));
            patch(Surface::Plane(plane), normal, ring.to_vec());
        }
        for i in (0..8).filter(|i| i & (1 << k) == 0) {
            let j = i ^ (1 << k);
            let n = direction(i, u) + direction(i, v);
            let cylinder = Cylinder::new(centre(i), axis, r, n.normalized().unwrap()).unwrap();
            patch(
                Surface::Cylinder(cylinder),
                n,
                vec![(i, u), (i, v), (j, v), (j, u)],
            );
        }
    }
    for i in 0..8 {
        let [x, y, z] = [0, 1, 2].map(|k| direction(i, k));
        let n = x + y + z;
        let sphere = Sphere::new(
            centre(i),
            r,
            (x - y).normalized().unwrap(),
            n.normalized().unwrap(),
        )
        .unwrap();
        patch(Surface::Sphere(sphere), n, vec![(i, 0), (i, 1), (i, 2)]);
    }
}
