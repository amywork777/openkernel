//! Mesh XT-restored bodies through the production tessellator. Keep
//! exchange, connectivity checks and geometric comparisons outside timing.
use openkernel_bench::Samples;
use openkernel_corpus::{boxes::Operation, mesh::measure_closed, spherical::overlap, tiled_cube};
use openkernel_math::Frame;
use openkernel_model::{tessellate, torus, FacetOptions};
use openkernel_topo::{compare, Body};
use openkernel_xt::{read_text, write_text};
use std::{f64::consts::PI, hint::black_box};

fn measure(name: &str, source: &Body, area: f64, volume: f64, euler: i64) {
    let file = write_text(&[source], &Default::default()).unwrap();
    let body = read_text(&file).unwrap().remove(0);
    compare(source, &body).unwrap();
    let options = FacetOptions::new(0.005, 0.15);
    let work = || tessellate(black_box(&body), black_box(&options)).unwrap();
    let mut samples = Samples::default();
    let mut count = 0;
    for round in 0..8 {
        let mesh = if round == 0 {
            work()
        } else {
            samples.time(work)
        };
        let triangles: Vec<_> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| i as usize))
            .collect();
        if round == 0 {
            count = triangles.len();
        }
        assert_eq!(count, triangles.len());
        assert_eq!(mesh.faces.len(), count);
        assert_eq!(mesh.normals.len(), count);
        let stats = measure_closed(&mesh.points, &triangles).unwrap();
        assert_eq!(stats.euler, euler);
        assert!((stats.area / area - 1.).abs() < 0.01, "{name} {stats:?}");
        assert!(
            (stats.signed_volume / volume - 1.).abs() < 0.02,
            "{name} {stats:?}"
        );
        if name == "tiled cube" {
            assert_eq!(count, 12288);
            assert_eq!(stats.area, 6.);
            assert!((stats.signed_volume - 1.).abs() < 1e-10);
        }
        let mut angle = 0_f64;
        for &[a, b, c] in &mesh.normals {
            for (x, y) in [(a, b), (b, c), (c, a)] {
                angle = angle.max(x.cross(y).norm().atan2(x.dot(y)));
            }
        }
        assert!(angle <= options.angle, "{name} normal angle {angle}");
        let mut gap = 0_f64;
        for (&t, &f) in mesh.triangles.iter().zip(&mesh.faces) {
            let s = body
                .surface(body.face(f).surface.unwrap())
                .def
                .as_basic()
                .unwrap();
            let [a, b, c] = t.map(|i| mesh.points[i as usize]);
            for p in [(a + b + c) / 3., (a + b) / 2., (b + c) / 2., (a + c) / 2.] {
                let distance = s.distance_to(p);
                assert!(distance.is_finite());
                gap = gap.max(distance);
            }
        }
        assert!(gap <= options.chord, "{name} gap {gap}");
        if round == 0 {
            println!(
                "{name} triangles {count} max normal angle {angle:.7} max sampled gap {gap:.7} area {:.6} signed volume {:.6}",
                stats.area, stats.signed_volume
            );
        }
    }
    samples.report(name, count as f64, "triangles");
}
// Independent surface integral in physical angle and normalized height,
// using the elliptical sections instead of the rational parameterization.
fn loft_area(n: usize) -> f64 {
    let mut sum = 0.;
    for i in 0..4 * n {
        let (s, c) = (2. * PI * (i as f64 + 0.5) / (4 * n) as f64).sin_cos();
        for j in 0..n {
            let t = (j as f64 + 0.5) / n as f64;
            let dx = -(2. + t) * s;
            let dy = (1. + t * t) * c;
            let det = dx * (4. * t + 2. * t * s) - dy * (1. + c);
            sum += (16. * (dx * dx + dy * dy) + det * det).sqrt();
        }
    }
    PI * (8. + sum / (2 * n * n) as f64)
}
fn main() {
    measure("tiled cube", &tiled_cube(32).unwrap(), 6., 1., 2);
    let lens = overlap(Operation::Intersection);
    measure("lens", &lens.body, lens.area, lens.volume, 2);
    measure(
        "torus",
        &torus(&Frame::world(), 3., 1.).unwrap(),
        12. * PI * PI,
        6. * PI * PI,
        0,
    );
    for (name, sample) in [
        ("rolled block", openkernel_corpus::rounded::rounded_box()),
        ("rounded cup", openkernel_corpus::turned::rounded_cup()),
    ] {
        measure(name, &sample.body, sample.area, sample.volume, 2);
    }
    let reference = loft_area(512);
    assert!((reference - loft_area(256)).abs() < 1e-3);
    measure(
        "rational loft",
        &openkernel_corpus::profiles::elliptical_loft(),
        reference,
        41. * PI / 3.,
        2,
    );
}
