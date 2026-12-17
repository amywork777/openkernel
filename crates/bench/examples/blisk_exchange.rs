//! Offline synthetic full-blisk exchange fixture and timing driver.
//! `generate out.xt`, `export in.xt out.step`, or `verify in.xt out.step`.
use openkernel_geom::{Curve, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, loft, mass_properties, subtract, unite, LoftOptions,
};
use openkernel_topo::Body;
use std::{f64::consts::PI, time::Instant};
fn ring(r: f64, h: f64) -> Body {
    subtract(
        &cylinder(&Frame::world(), r, h).unwrap(),
        &cylinder(&Frame::at(-Vec3::Z), r * 0.36, h + 2.).unwrap(),
    )
    .unwrap()
}
fn blisk() -> Body {
    let hub = ring(28., 14.);
    let edges: Vec<_> = hub.edges().collect();
    let hub = blend_edges(&hub, &edges, 1.2).unwrap();
    let mut result = vec![hub];
    for i in 0..32 {
        let a = i as f64 * 2. * PI / 32.;
        let radial = Vec3::new(a.cos(), a.sin(), 0.);
        let tangent = Vec3::Z.cross(radial);
        let sections: Vec<_> = (0..7)
            .map(|j| {
                let t = j as f64 / 6.;
                let twist = -0.6 + 1.05 * t;
                let x = tangent * twist.cos() + Vec3::Z * twist.sin();
                {
                    let c = radial * (26. + 40. * t)
                        + Vec3::Z * (7. + 6. * t * t)
                        + tangent * (6. * t * t);
                    let y = radial.cross(x);
                    let points = (0..35)
                        .map(|k| {
                            let a = 2. * PI * ((k + 31) % 32) as f64 / 32.;
                            c + x * ((3. + 2. * t) * a.cos())
                                + y * ((1.0 - 0.4 * t) * a.sin() + 2. * a.sin().powi(2))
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
                }
            })
            .collect();
        result.push(
            loft(
                &sections,
                &LoftOptions {
                    align: false,
                    ..Default::default()
                },
            )
            .unwrap(),
        );
    }

    let mut body = result.remove(0);
    for blade in result {
        body = unite(&body, &blade).unwrap();
    }
    let roots: Vec<_> = body
        .edges()
        .filter(|&e| {
            let faces = body.faces_of_edge(e);
            let supports: Vec<_> = faces
                .iter()
                .map(|&f| {
                    body.surface(body.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap()
                })
                .collect();
            supports.iter().any(|s| matches!(s, Surface::Nurbs(_)))
                && supports.iter().any(|s| matches!(s, Surface::Cylinder(_)))
        })
        .collect();
    assert_eq!(roots.len(), 32);
    let body = blend_edges(&body, &roots, 0.1).unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    body
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("generate") => {
            let body = blisk();
            std::fs::write(
                &args[2],
                openkernel_xt::write_text(&[&body], &Default::default()).unwrap(),
            )
            .unwrap();
        }
        Some(mode @ ("export" | "verify")) => {
            let body = openkernel_xt::read_text(&std::fs::read_to_string(&args[2]).unwrap())
                .unwrap()
                .remove(0);
            if mode == "export" {
                let start = Instant::now();
                let text =
                    openkernel_step::write_text(&body, openkernel_step::Schema::Ap214).unwrap();
                println!(
                    "export_seconds={} bytes={}",
                    start.elapsed().as_secs_f64(),
                    text.len()
                );
                std::fs::write(&args[3], text).unwrap();
            } else {
                let restored =
                    openkernel_step::read_text(&std::fs::read_to_string(&args[3]).unwrap())
                        .unwrap()
                        .remove(0);
                assert!(openkernel_topo::check(&restored).is_empty());
                let a = body.census();
                let b = restored.census();
                assert_eq!(
                    (a.regions, a.shells, a.faces, a.loops, a.fins, a.edges, a.vertices),
                    (b.regions, b.shells, b.faces, b.loops, b.fins, b.edges, b.vertices)
                );
                let a = mass_properties(&body).unwrap();
                let b = mass_properties(&restored).unwrap();
                assert!((a.volume - b.volume).abs() < a.volume.abs() * 1e-12);
                assert!((a.area - b.area).abs() < a.area.abs() * 1e-12);
                assert!(a.centre.distance(b.centre) < 1e-9);
                println!("original={a:?} restored={b:?}");
            }
        }
        _ => panic!("expected generate out.xt | export in.xt out.step | verify in.xt out.step"),
    }
}
