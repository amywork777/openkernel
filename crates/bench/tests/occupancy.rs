//! Off-boundary material probes for boolean and classification tests.
//! Sum oriented triangle solid angles independently of ray intersection.
//! Jacobson, Kavan and Sorkine-Hornung, equations 5–6. See SOURCES.md.
use openkernel_corpus::{
    boxes::{regularized, Operation::*},
    mesh::measure_closed,
    spherical::overlap,
    turned::{crossed_cylinders, tube},
};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, boolean, sphere, subtract, tessellate, BooleanOp, FacetOptions};
use openkernel_topo::Body;

fn winding(points: &[Vec3], triangles: &[[usize; 3]], p: Vec3) -> f64 {
    let mut sum = 0.;
    let mut correction = 0.;
    for t in triangles {
        let [a, b, c] = t.map(|i| (points[i] - p).normalized().expect("probe on vertex"));
        let det = a.dot(b.cross(c));
        let denom = 1. + a.dot(b) + b.dot(c) + c.dot(a);
        let term = det.atan2(denom) - correction;
        let next = sum + term;
        correction = (next - sum) - term;
        sum = next;
    }
    sum / std::f64::consts::TAU
}

fn probes(b: &Body, expected: &[(Vec3, bool)]) {
    let file = openkernel_xt::write_text(&[b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&file).unwrap().remove(0);
    let step_file = openkernel_step::write_text(&xt, openkernel_step::Schema::Ap214).unwrap();
    let step = openkernel_step::read_text(&step_file).unwrap().remove(0);
    for body in [b, &xt, &step] {
        let mesh = tessellate(body, &FacetOptions::new(0.005, 0.15)).unwrap();
        let faces: Vec<_> = mesh
            .triangles
            .iter()
            .map(|f| f.map(|k| k as usize))
            .collect();
        let stats = measure_closed(&mesh.points, &faces).unwrap();
        assert!(stats.signed_volume > 0.);
        for &(p, inside) in expected {
            let value = winding(&mesh.points, &faces, p);
            let want = if inside { 1. } else { 0. };
            assert!(
                (value - want).abs() < 1e-10,
                "{p:?} has winding {value}, expected {want}"
            );
        }
    }
}

#[test]
fn closed_void_through_bore_and_exterior() {
    let blank = block(&Frame::world(), 6., 6., 6.).unwrap();
    let centre = Vec3::Z * 3.;
    let void = block(&Frame::at(Vec3::Z * 2.), 2., 2., 2.).unwrap();
    let cavity = regularized(&blank, &void, Difference, 0.)
        .unwrap()
        .remove(0);
    let drilled = subtract(&blank, &void).unwrap();
    for body in [&cavity, &drilled] {
        probes(
            body,
            &[
                (centre, false),
                (Vec3::Z, true),
                (centre + 2. * Vec3::X, true),
                (centre + 4. * Vec3::X, false),
            ],
        );
    }
    probes(
        &tube().body,
        &[
            (centre, false),
            (centre + 2.5 * Vec3::X, true),
            (centre + 3.1 * Vec3::X, false),
            (centre + 1.9 * Vec3::X, false),
        ],
    );
}

#[test]
fn sphere_operations_distinguish_both_caps() {
    let [a, b] = [-Vec3::Z, Vec3::Z].map(|p| sphere(&Frame::at(p), 2.).unwrap());
    for (op, low, common, high) in [
        (Union, true, true, true),
        (Intersection, false, true, false),
        (Difference, true, false, false),
    ] {
        let actual = boolean(
            &a,
            &b,
            match op {
                Union => BooleanOp::Unite,
                Intersection => BooleanOp::Intersect,
                Difference => BooleanOp::Subtract,
            },
            &Default::default(),
        )
        .unwrap();
        for body in [&overlap(op).body, &actual] {
            probes(
                body,
                &[
                    (-2. * Vec3::Z, low),
                    (Vec3::ZERO, common),
                    (2. * Vec3::Z, high),
                    (2.1 * Vec3::X, false),
                ],
            );
        }
    }
}

#[test]
fn off_axis_crossed_cylinder_queries() {
    let mut points = vec![];
    for x in [-0.9, -0.3, 0.3, 0.9] {
        for y in [-0.7, 0., 0.7] {
            for z in [-0.9, -0.3, 0.3, 0.9] {
                let p = Vec3::new(x, y, z);
                points.push((p, y * y + (x * x).max(z * z) < 1.));
            }
        }
    }
    probes(&crossed_cylinders().body, &points);
}

#[test]
fn rotated_cubes_clip_to_an_octagonal_prism() {
    let common = openkernel_corpus::boxes::octagonal_overlap();
    let body = &common.body;
    let m = openkernel_model::mass_properties(body).unwrap();
    assert!((m.volume - common.volume).abs() < 1e-10);
    assert!((m.area - common.area).abs() < 1e-10);
    assert!(m.centre.distance(Vec3::Z * 1.5) < 1e-10);
    assert_eq!(body.census().faces, 10);
    assert_eq!(body.census().edges, 24);
    assert_eq!(body.census().vertices, 16);
    let mut points = vec![];
    for x in [-0.95, -0.6, 0., 0.6, 0.95] {
        for y in [-0.95, -0.6, 0., 0.6, 0.95] {
            for z in [0.5, 1.5, 2.5] {
                let p = Vec3::new(x, y, z);
                let one = x.abs() < 1. && y.abs() < 1. && (0.0..2.).contains(&z);
                let two = x.abs() + y.abs() < std::f64::consts::SQRT_2 && (1.0..3.).contains(&z);
                points.push((p, one && two));
            }
        }
    }
    probes(body, &points);
    let a = block(&Frame::world(), 2., 2., 2.).unwrap();
    let f = Frame::new(Vec3::Z, Vec3::Z, (Vec3::X + Vec3::Y).normalized().unwrap()).unwrap();
    let b = block(&f, 2., 2., 2.).unwrap();
    probes(&openkernel_model::intersect(&a, &b).unwrap(), &points);
}

#[test]
fn concentric_heel_offsets_leave_one_unit_of_material() {
    use openkernel_corpus::turned::rounded_cup;
    let mut samples = vec![
        (Vec3::Z * 0.5, true),
        (Vec3::Z * 1.1, false),
        (Vec3::Z * 4.9, false),
        (Vec3::new(3.5, 0., 4.9), true),
        (Vec3::new(3.5, 0., 5.1), false),
    ];
    // Probe both sides of each curved wall along its common normal.
    for k in 0..=8 {
        let (s, c) = (std::f64::consts::FRAC_PI_2 * k as f64 / 8.).sin_cos();
        for (r, inside) in [(0.45, false), (0.55, true), (1.45, true), (1.55, false)] {
            samples.push((Vec3::new(2.5 + c * r, 0., 1.5 - s * r), inside));
        }
    }
    probes(&rounded_cup().body, &samples);
}
