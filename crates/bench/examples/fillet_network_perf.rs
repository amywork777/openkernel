//! A synthetic dense curved-root benchmark, in millimetres.
//! cargo run --release -p openkernel-bench --example fillet_network_perf
use openkernel_geom::{Curve, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, loft, subtract, tessellate, unite, Body, FacetOptions, LoftOptions,
};
use std::{f64::consts::TAU, time::Instant};

fn blade(i: usize) -> Body {
    let angle = i as f64 * TAU / 32.;
    let radial = Vec3::new(angle.cos(), angle.sin(), 0.);
    let tangent = Vec3::Z.cross(radial);
    let sections: Vec<_> = (0..7)
        .map(|j| {
            let t = j as f64 / 6.;
            let twist = -0.6 + 1.05 * t;
            let x = tangent * twist.cos() + Vec3::Z * twist.sin();
            let y = radial.cross(x);
            let centre =
                radial * (26. + 40. * t) + Vec3::Z * (7. + 6. * t * t) + tangent * (6. * t * t);
            let points = (0..35)
                .map(|k| {
                    let a = TAU * ((k + 31) % 32) as f64 / 32.;
                    centre
                        + x * ((3. + 2. * t) * a.cos())
                        + y * ((1. - 0.4 * t) * a.sin() + 2. * a.sin().powi(2))
                })
                .collect();
            Curve::Nurbs(
                NurbsCurve::new(
                    3,
                    KnotVector::new((0..39).map(|k| k as f64 - 3.).collect()).unwrap(),
                    points,
                    None,
                )
                .unwrap(),
            )
        })
        .collect();
    loft(
        &sections,
        &LoftOptions {
            align: false,
            ..Default::default()
        },
    )
    .unwrap()
}

fn main() {
    let count = std::env::args()
        .nth(1)
        .map(|s| s.parse::<usize>().unwrap())
        .unwrap_or(32);
    assert!((1..=32).contains(&count));
    let hub = cylinder(&Frame::world(), 28., 14.).unwrap();
    let bore = cylinder(&Frame::at(-Vec3::Z), 10.08, 16.).unwrap();
    let hub = subtract(&hub, &bore).unwrap();
    let edges: Vec<_> = hub.edges().collect();
    let mut body = blend_edges(&hub, &edges, 1.2).unwrap();
    let blades: Vec<_> = (0..count).map(blade).collect();
    let started = Instant::now();
    for blade in &blades {
        body = unite(&body, blade).unwrap();
    }
    let fusion = started.elapsed();
    let roots: Vec<_> = body
        .edges()
        .filter(|&e| {
            let surfaces: Vec<_> = body
                .faces_of_edge(e)
                .iter()
                .map(|&f| {
                    body.surface(body.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                })
                .collect();
            surfaces.iter().any(|s| matches!(s, Surface::Nurbs(_)))
                && surfaces.iter().any(|s| matches!(s, Surface::Cylinder(_)))
        })
        .collect();
    assert_eq!(roots.len(), count);
    let started = Instant::now();
    let rounded = blend_edges(&body, &roots, 0.1).unwrap();
    let blends = started.elapsed();
    assert!(openkernel_topo::check(&rounded).is_empty());
    assert_eq!(
        rounded
            .regions()
            .filter(|&r| rounded.region(r).solid)
            .count(),
        1
    );
    let started = Instant::now();
    let mesh = tessellate(&rounded, &FacetOptions::new(0.1, 0.15)).unwrap();
    let meshing = started.elapsed();
    assert!(mesh.is_closed());
    println!(
        "{{\"roots\":{count},\"fusion_seconds\":{},\"blend_seconds\":{},\"mesh_seconds\":{},\"triangles\":{}}}",
        fusion.as_secs_f64(), blends.as_secs_f64(), meshing.as_secs_f64(), mesh.triangles.len()
    );
}
