use openkernel_corpus::profiles::elliptical_loft;
use openkernel_geom::Surface;
use openkernel_math::Vec3;
use openkernel_topo::{check, compare, Body};

fn sections(b: &Body) {
    let faults = check(b);
    assert!(faults.is_empty(), "{faults:?}");
    let s = b
        .surfaces()
        .find_map(|s| match b.surface(s).def.as_basic()? {
            Surface::Nurbs(n) => Some(n),
            _ => None,
        })
        .unwrap();
    assert!(s.is_rational());
    assert_eq!(s.is_periodic(), (true, false));
    for j in 0..=16 {
        let t = j as f64 / 16.;
        for i in 0..=64 {
            let p = s.point(i as f64 / 16., t);
            let x = (p.x - t) / (2. + t);
            let y = (p.y - 2. * t * t) / (1. + t * t);
            assert!((p.z - 4. * t).abs() < 1e-12);
            assert!((x * x + y * y - 1.).abs() < 1e-12);
            let n = s.normal(i as f64 / 16., t).unwrap();
            // Implicit gradient of x²+y² along the moving ellipse.
            let nx = x / (2. + t);
            let ny = y / (1. + t * t);
            let nz = -(nx * (1. + x) + ny * (4. * t + 2. * t * y)) / 4.;
            assert!(n.distance(Vec3::new(nx, ny, nz).normalized().unwrap()) < 1e-11);
        }
    }
}

#[test]
fn rational_loft_retains_elliptical_sections_through_both_formats() {
    let b = elliptical_loft();
    sections(&b);
    let text = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&text).unwrap().remove(0);
    compare(&b, &xt).unwrap();
    sections(&xt);
    let file = openkernel_step::write_text(&xt, openkernel_step::Schema::Ap214).unwrap();
    let step = openkernel_step::read_text(&file).unwrap().remove(0);
    sections(&step);
}
