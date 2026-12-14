//! Cost of building oblique prisms and corrugated hollow shafts.
//! The profiles, exchange and independent section integrals are untimed.
use openkernel_bench::Samples;
use openkernel_math::Vec3;
use openkernel_model::{extrude, mass_properties, revolve, Profile};
use openkernel_topo::{check, compare, Body};
use std::{
    f64::consts::{PI, TAU},
    hint::black_box,
};

fn run(name: &str, faces: usize, area: f64, volume: f64, centre: Vec3, build: impl Fn() -> Body) {
    let mut task = Samples::default();
    let mut mass = Samples::default();
    for round in 0..8 {
        let body = if round == 0 {
            build()
        } else {
            task.time(&build)
        };
        assert_eq!(body.census().faces, faces);
        assert!(check(&body).is_empty());
        let integrate = || mass_properties(black_box(&body)).unwrap();
        let m = if round == 0 {
            integrate()
        } else {
            mass.time(integrate)
        };
        assert!((m.area / area - 1.).abs() < 1e-9, "{m:?}, expected {area}");
        assert!(
            (m.volume / volume - 1.).abs() < 1e-9,
            "{m:?}, expected {volume}"
        );
        assert!(
            m.centre.distance(centre) < 1e-8,
            "{m:?}, expected {centre:?}"
        );
        let file = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let restored = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(&body, &restored).unwrap();
    }
    println!("{name}, {faces} faces");
    task.report("sweep", faces as f64, "faces");
    mass.report("mass", faces as f64, "faces");
}

fn prism(n: usize) {
    let angle = TAU / n as f64;
    let section: Vec<_> = (0..n)
        .map(|i| {
            let (s, c) = (angle * i as f64).sin_cos();
            Vec3::new(3. * c, 3. * s, 0.)
        })
        .collect();
    let v = Vec3::new(3., -4., 12.);
    let profile = Profile::polygon(Vec3::Z, &section).unwrap();
    let base = 4.5 * n as f64 * angle.sin();
    let sides: f64 = (0..n)
        .map(|i| (section[(i + 1) % n] - section[i]).cross(v).norm())
        .sum();
    run(
        "oblique prism",
        n + 2,
        2. * base + sides,
        base * v.z,
        0.5 * v,
        || extrude(black_box(&profile), black_box(v)).unwrap(),
    );
}

fn shaft(n: usize) {
    // Alternate the outer radius between 3 and 4 at every unit of
    // height. The bore has radius 2. Reflection in the midplane
    // preserves the profile for any even span count.
    assert_eq!(n % 2, 0);
    let h = n as f64;
    let mut section: Vec<_> = (0..=n)
        .map(|i| Vec3::new(3. + (i % 2) as f64, 0., i as f64))
        .collect();
    section.extend([Vec3::new(2., 0., h), Vec3::new(2., 0., 0.)]);
    let profile = Profile::polygon(-Vec3::Y, &section).unwrap();
    let area = PI * (10. + h * (7. * 2_f64.sqrt() + 4.));
    let volume = PI * h * (37. / 3. - 4.);
    run(
        "corrugated shaft",
        n + 3,
        area,
        volume,
        Vec3::Z * (h / 2.),
        || revolve(black_box(&profile), Vec3::ZERO, Vec3::Z).unwrap(),
    );
}

fn main() {
    for n in [32, 256] {
        prism(n);
        shaft(n);
    }
}
