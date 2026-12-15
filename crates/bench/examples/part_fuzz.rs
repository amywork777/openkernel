//! One replayable synthetic part per process. See the offline part_fuzz.py.
//! Inputs are millimetres, except for the last dimensionless parameter.
use openkernel_geom::{Curve, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, chamfer_edges, cylinder, hollow, intersect, loft, mass_properties,
    subtract, tessellate, unite, Body, FacetOptions, LoftOptions,
};
use openkernel_topo::{check, Sense};
use std::env;
#[path = "part_fuzz/exchange.rs"]
mod exchange;

fn build(kind: &str, [w, d, h, r, x, y, q]: [f64; 7]) -> Body {
    let origin = Frame::world();
    let blank = block(&origin, w, d, h).unwrap();
    let bore = |radius| cylinder(&Frame::at(Vec3::new(x, y, -h)), radius, 4. * h).unwrap();
    let upright = || {
        blank
            .edges()
            .filter(|&e| {
                let [a, b] = blank.edge_ends(e).unwrap().map(|v| blank.position(v));
                (a - b).z.abs() > 0.5 * h
            })
            .collect::<Vec<_>>()
    };
    match kind {
        "tray" | "cup" => {
            let outside = if kind == "tray" {
                blank.clone()
            } else {
                cylinder(&origin, w / 2., h).unwrap()
            };
            let top = outside
                .faces()
                .find(|&f| outside.face_normal(f, 0., 0.).unwrap().z > 0.999)
                .unwrap();
            hollow(&outside, r, &[top]).unwrap()
        }
        "bevel" => chamfer_edges(&blank, &upright(), r).unwrap(),
        "hub" => {
            let hub = cylinder(&origin, w / 2., h).unwrap();
            chamfer_edges(&hub, &hub.edges().collect::<Vec<_>>(), r).unwrap()
        }
        "barrel" | "slice" => {
            // Revolve a weighted quadratic meridian between circular caps.
            let mut part = cylinder(&origin, r, h).unwrap();
            let profile = NurbsCurve::new(
                2,
                KnotVector::bezier(2, 0., 1.).unwrap(),
                vec![
                    Vec3::X * r,
                    Vec3::new(r + x, 0., h * 0.5 + y),
                    Vec3::new(r, 0., h),
                ],
                Some(vec![1., q, 1.]),
            )
            .unwrap();
            let wall = part
                .faces()
                .find(|&f| part.face(f).loops.len() == 2)
                .unwrap();
            let surface = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
            let id = part.add_surface(Surface::Nurbs(surface), Sense::Positive);
            let old = part.face(wall).surface.unwrap();
            part.set_face_surface(wall, Some(id), Sense::Positive);
            part.discard_if_unused(old);
            assert_eq!(check(&part), []);
            if kind == "barrel" {
                part
            } else {
                let lower = block(&Frame::at(-Vec3::Z * h), 4. * r, 4. * r, 1.5 * h).unwrap();
                intersect(&part, &lower).unwrap()
            }
        }
        "lobed" | "pierced" => {
            // Uniform periodic cubic, three repeated poles at the seam.
            let section = |z| {
                let poles = (0..15)
                    .map(|i| {
                        let t = std::f64::consts::TAU * (i % 12) as f64 / 12.;
                        let radius = r * (1. + q * (3. * t).cos());
                        Vec3::new(radius * t.cos(), radius * t.sin(), z)
                    })
                    .collect();
                let knots = KnotVector::new((0..19).map(|i| i as f64 - 3.).collect()).unwrap();
                Curve::Nurbs(NurbsCurve::new(3, knots, poles, None).unwrap())
            };
            let part = loft(&[section(0.), section(h)], &LoftOptions::default()).unwrap();
            if kind == "lobed" {
                part
            } else {
                subtract(&part, &bore(r * 0.25)).unwrap()
            }
        }
        "breakout" => subtract(&blank, &bore(r)).unwrap(),
        "boss" => {
            let post = cylinder(&Frame::at(Vec3::new(x, y, h * 0.9)), r, h).unwrap();
            let raised = unite(&blank, &post).unwrap();
            subtract(&raised, &bore(r * q)).unwrap()
        }
        "common" | "fuse" => {
            let frame = Frame::new(
                Vec3::new(x, y, h * 0.2),
                Vec3::Z,
                Vec3::new(q.cos(), q.sin(), 0.),
            )
            .unwrap();
            let other = block(&frame, w * 0.75, d * 0.8, h * 1.2).unwrap();
            if kind == "common" {
                intersect(&blank, &other).unwrap()
            } else {
                unite(&blank, &other).unwrap()
            }
        }
        "cross" => {
            let a = cylinder(
                &Frame::from_z(Vec3::new(-w, y, h / 2.), Vec3::X).unwrap(),
                r,
                2. * w,
            )
            .unwrap();
            let b = cylinder(
                &Frame::from_z(Vec3::new(x, -d, h / 2.), Vec3::Y).unwrap(),
                r,
                2. * d,
            )
            .unwrap();
            subtract(&subtract(&blank, &a).unwrap(), &b).unwrap()
        }
        "round" => blend_edges(&blank, &blank.edges().collect::<Vec<_>>(), r).unwrap(),
        "plate" => {
            let rounded = blend_edges(&blank, &upright(), r).unwrap();
            subtract(&rounded, &bore(h * q)).unwrap()
        }
        "rim" => {
            let hub = cylinder(&origin, w / 2., h).unwrap();
            blend_edges(&hub, &hub.edges().collect::<Vec<_>>(), r).unwrap()
        }
        _ => panic!("unknown part"),
    }
}

fn main() {
    let mut args = env::args().skip(1);
    let kind = args.next().unwrap();
    let mut p = [0.; 7];
    for (i, value) in p.iter_mut().enumerate() {
        *value = args.next().unwrap().parse::<f64>().unwrap() * if i == 6 { 1. } else { 0.001 };
    }
    let body = build(&kind, p);
    assert_eq!(check(&body), []);
    assert_eq!(body.regions().filter(|&i| body.region(i).solid).count(), 1);
    let m = mass_properties(&body).unwrap();
    assert!(m.volume > 0. && m.area > 0. && m.centre.is_finite());
    let mesh = tessellate(&body, &FacetOptions::new(p[2] * 0.001, 0.16)).unwrap();
    assert!(mesh.is_closed(), "open mesh");
    assert!(
        (mesh.volume() / m.volume - 1.).abs() < 0.01,
        "mesh volume drift"
    );
    if let Some(mode) = args.next() {
        assert_eq!(mode, "exchange");
        exchange::run(body, args.next().unwrap().parse().unwrap(), p[2]);
        return;
    }
    println!(
        "{} {} {} {} {}",
        m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
    );
}
