//! Offline draft/blend compositions, patterns and contact conservation.
use openkernel_geom::{Curve, Plane, Surface};
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, circular_pattern, cone, copy_under, cylinder, draft_faces, intersect,
    linear_pattern, mass_properties, sphere, split_by_plane, subtract, tessellate, torus, unite,
    Body, BooleanError, FacetOptions,
};
use openkernel_topo::check;
use std::f64::consts::{PI, TAU};
#[path = "part_fuzz/exchange.rs"]
mod exchange;
fn volume(b: &Body) -> f64 {
    mass_properties(b).unwrap().volume
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8 * b.abs().max(1e-12), "{a} != {b}");
}
fn sound(b: &Body, size: f64) {
    assert_eq!(check(b), []);
    let m = mass_properties(b).unwrap();
    // A thin lens needs a chord target relative to its thickness, not to
    // the uncut primitive's radius, to bound relative volume error.
    let chord = (size * 0.0005).min(0.002 * m.volume / m.area);
    let mesh = tessellate(b, &FacetOptions::new(chord, 0.12)).unwrap();
    assert!(mesh.is_closed(), "open mesh");
    let m = mass_properties(b).unwrap();
    assert!(m.volume > 0. && m.area > 0.);
    assert!(
        (mesh.volume() / m.volume - 1.).abs() < 0.01,
        "mesh volume drift"
    );
}
fn boolean_pair(a: &Body, b: &Body, common: f64, size: f64) -> Body {
    let u = unite(a, b).expect("union");
    sound(&u, size);
    close(volume(&u), volume(a) + volume(b) - common);
    let reverse = unite(b, a).expect("reverse union");
    close(volume(&reverse), volume(&u));
    match intersect(a, b) {
        Ok(c) => {
            sound(&c, size);
            close(volume(&c), common);
        }
        Err(BooleanError::Empty) if common == 0. => {}
        e => panic!("intersection: {e:?}"),
    }
    let remainder = volume(a) - common;
    match subtract(a, b) {
        Ok(c) => {
            sound(&c, size);
            close(volume(&c), remainder);
        }
        Err(BooleanError::Empty) if remainder.abs() < 1e-12 * volume(a) => {}
        e => panic!("subtraction: {e:?}"),
    }
    u
}
fn main() {
    let mut args = std::env::args().skip(1);
    let kind = args.next().unwrap();
    let mut p = [0.; 7];
    for (i, v) in p.iter_mut().enumerate() {
        *v = args.next().unwrap().parse::<f64>().unwrap() * if i < 6 { 0.001 } else { 1. };
    }
    let [w, d, h, r, x, y, q] = p;
    let t = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), q)
        .unwrap()
        .then(&Transform::translation(Vec3::new(x, y, h)));
    let perturb = match (q * 10.) as usize % 3 {
        0 => -1e-4,
        1 => 0.,
        _ => 1e-4,
    };
    let body = match kind.as_str() {
        "draft_fillet_round" | "draft_fillet_block" | "draft_rejoin" | "pattern_pegs"
        | "pattern_duplicate" => {
            let blank = if kind == "draft_fillet_block" {
                block(&Frame::world(), w, d, h).unwrap()
            } else {
                cylinder(&Frame::world(), w * 0.3, h).unwrap()
            };
            let faces:Vec<_>=blank.faces().filter(|&f|!matches!(blank.surface(blank.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p))if p.normal.dot(Vec3::Z).abs()>0.9)).collect();
            let angle = ((q - 1.5) * 0.08 * w / h).atan();
            let drafted = draft_faces(
                &blank,
                &faces,
                &Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap(),
                Vec3::Z,
                angle,
            )
            .unwrap();
            let edges: Vec<_> = drafted
                .edges()
                .filter(|&e| match drafted.edge_curve(e).unwrap().0 {
                    Curve::Circle(c) => c.centre.z > h * 0.5,
                    _ => {
                        let [a, b] = drafted.edge_ends(e).unwrap();
                        drafted.position(a).z > h * 0.5 && drafted.position(b).z > h * 0.5
                    }
                })
                .collect();
            let rounded = blend_edges(&drafted, &edges, r.min(d * 0.15).min(h * 0.15) * 0.3)
                .expect("draft then fillet");
            assert!(volume(&rounded) < volume(&drafted));
            if kind == "draft_rejoin" {
                let split = split_by_plane(&rounded, Vec3::Z * (h * 0.55), Vec3::new(0.4, 0.2, 1.))
                    .unwrap();
                let result =
                    unite(&split.above.unwrap(), &split.below.unwrap()).expect("split/rejoin");
                close(volume(&result), volume(&rounded));
                result
            } else if kind == "pattern_pegs" || kind == "pattern_duplicate" {
                let peg = copy_under(&rounded, &Transform::translation(Vec3::X * w));
                let pegs = circular_pattern(
                    &peg,
                    Vec3::ZERO,
                    Vec3::Z,
                    TAU / 5.,
                    if kind == "pattern_duplicate" { 6 } else { 5 },
                )
                .unwrap();
                let base = cylinder(&Frame::at(-Vec3::Z * h * 0.2), w * 1.5, h * 0.2).unwrap();
                let result = unite(&base, &pegs).expect("pattern/base contact");
                close(volume(&result), volume(&base) + 5. * volume(&rounded));
                result
            } else {
                rounded
            }
        }
        "tangent_line_chain" | "tangent_circle_pattern" | "tangent_ring_chain" => {
            let (body, count, expected) = if kind == "tangent_ring_chain" {
                let ring = torus(&Frame::world(), w * 0.6, w * 0.12).unwrap();
                let ring = copy_under(&ring, &t);
                (
                    linear_pattern(&ring, t.vector(Vec3::Z * w * 0.24), 4).unwrap(),
                    4,
                    4. * volume(&ring),
                )
            } else if kind == "tangent_circle_pattern" {
                let rod = cylinder(&Frame::at(Vec3::X * w), w * 0.5, h).unwrap();
                let rod = copy_under(&rod, &t);
                (
                    circular_pattern(&rod, t.point(Vec3::ZERO), t.vector(Vec3::Z), TAU / 6., 6)
                        .unwrap(),
                    6,
                    6. * volume(&rod),
                )
            } else {
                let rod = cylinder(&Frame::world(), w * 0.3, h).unwrap();
                let rod = copy_under(&rod, &t);
                (
                    linear_pattern(&rod, t.vector(Vec3::X * w * 0.6), 5).unwrap(),
                    5,
                    5. * volume(&rod),
                )
            };
            close(volume(&body), expected);
            assert_eq!(
                body.regions().filter(|&r| body.region(r).solid).count(),
                count
            );
            body
        }
        "tangent_plate" | "tangent_ring_plug" | "tangent_shell_fill" => {
            let (a, b) = if kind == "tangent_plate" {
                let plate = block(&Frame::world(), 3. * w, 2. * d, h).unwrap();
                let rod = cylinder(
                    &Frame::from_z(Vec3::new(-w, 0., h + w * 0.1), Vec3::X).unwrap(),
                    w * 0.1,
                    2. * w,
                )
                .unwrap();
                (plate, rod)
            } else if kind == "tangent_ring_plug" {
                (
                    torus(&Frame::world(), w * 0.6, w * 0.12).unwrap(),
                    cylinder(&Frame::at(-Vec3::Z * w * 0.18), w * 0.48, w * 0.36).unwrap(),
                )
            } else {
                let tube = subtract(
                    &cylinder(&Frame::world(), w, h).unwrap(),
                    &cylinder(&Frame::world(), w * 0.8, h).unwrap(),
                )
                .unwrap();
                (
                    tube,
                    cylinder(&Frame::at(Vec3::X * w * 0.6), w * 0.2, h).unwrap(),
                )
            };
            let a = copy_under(&a, &t);
            let b = copy_under(&b, &t);
            let result = boolean_pair(&a, &b, 0., w);
            close(
                mass_properties(&result).unwrap().area,
                mass_properties(&a).unwrap().area + mass_properties(&b).unwrap().area,
            );
            assert_eq!(
                result.regions().filter(|&r| result.region(r).solid).count(),
                2
            );
            result
        }
        "pattern_ring" => {
            let radius = w * 0.3;
            let distance = 2. * w * (PI / 12.).sin();
            let lens = 2. * radius * radius * (distance / (2. * radius)).acos()
                - 0.5 * distance * (4. * radius * radius - distance * distance).sqrt();
            let peg = cylinder(&Frame::at(Vec3::X * w), radius, h).unwrap();
            let ring = circular_pattern(&peg, Vec3::ZERO, Vec3::Z, TAU / 12., 12).unwrap();
            close(volume(&ring), 12. * (PI * radius * radius - lens) * h);
            ring
        }
        "pattern_boxes" => {
            let b = block(&Frame::world(), w, d, h).unwrap();
            let step = w * (1. + perturb);
            let row = linear_pattern(&b, Vec3::X * step, 4).unwrap();
            close(volume(&row), (w + 3. * step.min(w)) * d * h);
            row
        }
        "tangent_cylinders" | "tangent_spheres" => {
            let radius = w * 0.3;
            let gap = 2. * radius * (1. + perturb);
            let a = if kind == "tangent_spheres" {
                sphere(&Frame::world(), radius).unwrap()
            } else {
                cylinder(&Frame::world(), radius, h).unwrap()
            };
            let b = copy_under(&a, &Transform::translation(Vec3::X * gap));
            let common = if gap >= 2. * radius {
                0.
            } else if kind == "tangent_spheres" {
                PI * (4. * radius + gap) * (2. * radius - gap).powi(2) / 12.
            } else {
                (2. * radius * radius * (gap / (2. * radius)).acos()
                    - 0.5 * gap * (4. * radius * radius - gap * gap).sqrt())
                    * h
            };
            let a = copy_under(&a, &t);
            let b = copy_under(&b, &t);
            boolean_pair(&a, &b, common, w)
        }
        "coincident_cylinder" | "coincident_cone" | "coincident_block" => {
            let a = match kind.as_str() {
                "coincident_cylinder" => cylinder(&Frame::world(), w * 0.3, h).unwrap(),
                "coincident_cone" => cone(&Frame::world(), w * 0.3, w * 0.2, h).unwrap(),
                _ => block(&Frame::world(), w, d, h).unwrap(),
            };
            let b = copy_under(
                &a,
                &Transform::rotation(
                    Vec3::ZERO,
                    Vec3::Z,
                    if kind == "coincident_block" { PI } else { q },
                )
                .unwrap(),
            );
            boolean_pair(&copy_under(&a, &t), &copy_under(&b, &t), volume(&a), w)
        }
        _ => panic!("unknown family"),
    };
    sound(&body, w);
    let m = mass_properties(&body).unwrap();
    let moved = copy_under(&body, &t);
    sound(&moved, w);
    let n = mass_properties(&moved).unwrap();
    close(m.volume, n.volume);
    close(m.area, n.area);
    assert!(t.point(m.centre).distance(n.centre) < 1e-8 * w.max(1.));
    if let Some(mode) = args.next() {
        assert_eq!(mode, "exchange");
        exchange::run(moved, args.next().unwrap().parse().unwrap(), h);
    } else {
        println!(
            "{} {} {} {} {}",
            n.volume, n.area, n.centre.x, n.centre.y, n.centre.z
        );
    }
}
