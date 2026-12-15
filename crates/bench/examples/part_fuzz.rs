//! One replayable synthetic part per process. See the offline part_fuzz.py.
//! Inputs are millimetres, except for the last dimensionless parameter.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, intersect, mass_properties, subtract, tessellate, unite, Body,
    FacetOptions,
};
use openkernel_topo::check;
use std::env;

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
    println!(
        "{} {} {} {} {}",
        m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
    );
}
