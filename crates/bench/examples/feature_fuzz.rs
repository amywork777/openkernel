//! Composed blends, bores and shells, with independent volume controls.
//! Dimensions are millimetres; the last argument is a placement angle.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, copy_under, cylinder, hollow, mass_properties, subtract, tessellate, Body,
    FacetOptions,
};
use openkernel_topo::check;
use std::f64::consts::PI;
#[path = "part_fuzz/exchange.rs"]
mod exchange;

fn rounded_volume(w: f64, d: f64, h: f64, r: f64) -> f64 {
    let (a, b, c) = (w - 2. * r, d - 2. * r, h - 2. * r);
    a * b * c
        + 2. * r * (a * b + a * c + b * c)
        + PI * r * r * (a + b + c)
        + 4. * PI * r * r * r / 3.
}

fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap();
    let mut p = [0.; 7];
    for (i, v) in p.iter_mut().enumerate() {
        *v = args.next().unwrap().parse::<f64>().unwrap() * if i < 6 { 0.001 } else { 1. };
    }
    let [w, d, h, r, t, bore, angle] = p;
    let blank = block(&Frame::world(), w, d, h).unwrap();
    let (body, expected) = match kind.as_str() {
        "rounded_shell" | "rounded_tray" => {
            let edges = blank
                .edges()
                .filter(|&e| {
                    kind == "rounded_shell" || {
                        let [a, b] = blank.edge_ends(e).unwrap();
                        (blank.position(a) - blank.position(b))
                            .cross(Vec3::Z)
                            .norm()
                            < 1e-12
                    }
                })
                .collect::<Vec<_>>();
            let rounded = blend_edges(&blank, &edges, r).unwrap();
            let open = if kind == "rounded_tray" {
                vec![rounded
                    .faces()
                    .find(|&f| rounded.face_normal(f, 0., 0.) == Some(Vec3::Z))
                    .unwrap()]
            } else {
                vec![]
            };
            let expected = if kind == "rounded_tray" {
                let area = |a: f64, b: f64, s: f64| a * b - (4. - PI) * s * s;
                area(w, d, r) * h - area(w - 2. * t, d - 2. * t, r - t) * (h - t)
            } else {
                rounded_volume(w, d, h, r)
                    - rounded_volume(w - 2. * t, d - 2. * t, h - 2. * t, r - t)
            };
            (hollow(&rounded, t, &open).unwrap(), Some(expected))
        }
        "drilled_shell" => {
            let tool = cylinder(&Frame::at(-Vec3::Z * h), bore, 3. * h).unwrap();
            let drilled = subtract(&blank, &tool).unwrap();
            let outer = (w * d - PI * bore * bore) * h;
            let inner = ((w - 2. * t) * (d - 2. * t) - PI * (bore + t).powi(2)) * (h - 2. * t);
            (hollow(&drilled, t, &[]).unwrap(), Some(outer - inner))
        }
        "rimmed_cup" => {
            let rod = cylinder(&Frame::world(), w / 2., h).unwrap();
            let rounded = blend_edges(&rod, &rod.edges().collect::<Vec<_>>(), r).unwrap();
            let lid = rounded
                .faces()
                .find(|&f| rounded.face_normal(f, 0., 0.) == Some(Vec3::Z))
                .unwrap();
            (hollow(&rounded, t, &[lid]).unwrap(), None)
        }
        _ => panic!("unknown composition"),
    };
    assert_eq!(check(&body), []);
    let transform = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), angle)
        .unwrap()
        .then(&Transform::translation(Vec3::new(
            w * 0.3,
            d * 0.4,
            h * 0.2,
        )));
    let body = copy_under(&body, &transform);
    assert_eq!(check(&body), []);
    let m = mass_properties(&body).unwrap();
    if let Some(v) = expected {
        assert!(
            (m.volume / v - 1.).abs() < 1e-8,
            "volume {} expected {v}",
            m.volume
        );
    }
    // Thin material needs a chord bound relative to its enclosed volume,
    // not just its overall dimensions, to support the relative-volume check.
    let chord = (h * 0.001).min(0.005 * m.volume / m.area);
    let mesh = tessellate(&body, &FacetOptions::new(chord, 0.16)).unwrap();
    assert!(mesh.is_closed(), "open mesh");
    assert!(
        (mesh.volume() / m.volume - 1.).abs() < 0.01,
        "mesh volume drift"
    );
    if let Some(mode) = args.next() {
        assert_eq!(mode, "exchange");
        exchange::run(body, args.next().unwrap().parse().unwrap(), h);
    } else {
        println!(
            "{} {} {} {} {}",
            m.volume, m.area, m.centre.x, m.centre.y, m.centre.z
        );
    }
}
