//! Exchange only numeric samples on the synthetic boundary. Never infer
//! a mass discrepancy from a mesh chord or a point on an untrimmed surface.
use super::{Body, Curve, Vec3};
use openkernel_model::{Mesh, Probe};

pub(super) fn samples(body: &Body, mesh: &Mesh) {
    let print = |p: Vec3| println!("{} {} {}", p.x, p.y, p.z);
    for vertex in body.vertices() {
        print(body.position(vertex));
    }
    for e in body.edges() {
        let (curve, _) = body.edge_curve(e).unwrap();
        let interval = body.edge_interval(e).unwrap();
        let n = if body.edge_ends(e).is_none() {
            8
        } else if matches!(curve, Curve::Line(_)) {
            1
        } else {
            3
        };
        for i in 0..n {
            print(curve.point(interval.at((i as f64 + 0.5) / n as f64)));
        }
    }
    // Include each secondary trace. A representative curve alone
    // misses differences on a tolerant joint.
    for e in body.edges().filter(|&e| body.edge(e).tolerance.is_some()) {
        for &fin in body.edge(e).fins.iter().skip(1) {
            let (c, _) = body.fin_curve(fin).unwrap();
            let interval = body.fin_interval(fin).unwrap();
            for t in [0.17, 0.51, 0.83] {
                print(c.point(interval.at(t)));
            }
        }
    }
    // Project chord midpoints back to the bounded solid, including
    // spline walls. Spread the samples over the tessellated face.
    let probe = Probe::new(body).unwrap();
    for face in body.faces() {
        let triangles: Vec<_> = mesh
            .triangles
            .iter()
            .zip(&mesh.faces)
            .filter(|(_, f)| **f == face)
            .map(|(t, _)| t.map(|i| mesh.points[i as usize]))
            .collect();
        let n = triangles.len().min(3);
        for i in 0..n {
            let [a, b, c] = triangles[(2 * i + 1) * triangles.len() / (2 * n)];
            print(probe.nearest((a + b + c) / 3.).point);
        }
    }
}

pub(super) fn residuals(body: &Body) {
    let probe = Probe::new(body).unwrap();
    for line in std::io::stdin().lines() {
        let line = line.unwrap();
        let xyz: Vec<f64> = line
            .split_whitespace()
            .map(|s| s.parse().unwrap())
            .collect();
        let [x, y, z] = xyz[..] else {
            panic!("expected a point")
        };
        println!("{}", probe.nearest(Vec3::new(x, y, z)).distance);
    }
}
