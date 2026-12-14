use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, cylinder, mass_properties, subtract, tessellate, FacetOptions};
use openkernel_topo::{check, compare};
use std::f64::consts::PI;
#[test]
fn repeated_through_and_counterbores() {
    let n = 3;
    let s = 2. * n as f64;
    let mut b = block(&Frame::world(), s, s, 2.).unwrap();
    let mut a = 2. * s * s + 8. * s;
    let mut v = s * s * 2.;
    for i in 0..n * n {
        let x = 1. + 2. * ((i % n) as f64) - s / 2.;
        let y = 1. + 2. * ((i / n) as f64) - s / 2.;
        for (r, z) in [(0.5, -1.), (0.75, 1.5)] {
            let tool = cylinder(&Frame::at(Vec3::new(x, y, z)), r, 4.).unwrap();
            b = subtract(&b, &tool).unwrap_or_else(|e| panic!("hole {i} at {z}: {e:?}"));
            assert!(check(&b).is_empty());
            if z < 0. {
                a += 1.5 * PI;
                v -= 0.5 * PI;
            } else {
                a += 0.25 * PI;
                v -= 0.5 * PI * (0.75 * 0.75 - 0.25);
            }
            let m = mass_properties(&b).unwrap();
            assert!(
                (m.volume - v).abs() < 1e-8 && (m.area - a).abs() < 1e-8,
                "hole {i} at {z} {m:?} want v={v} a={a}"
            );
        }
    }
    assert_eq!(b.census().faces, 6 + 3 * n * n);
    let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(&b, &copy).unwrap();
    let text = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
    let mut parts = openkernel_step::read_text(&text).unwrap();
    assert_eq!(parts.len(), 1);
    let result = parts.remove(0);
    let m = mass_properties(&result).unwrap();
    assert!((m.volume - v).abs() < 1e-8 && (m.area - a).abs() < 1e-8);
    let mesh = tessellate(&result, &FacetOptions::new(0.002, 0.12)).unwrap();
    let tris: Vec<_> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|i| i as usize))
        .collect();
    let stats = openkernel_corpus::mesh::measure_closed(&mesh.points, &tris).unwrap();
    assert_eq!(stats.euler, 2 - 2 * (n * n) as i64);
    assert!((stats.signed_volume / v - 1.).abs() < 0.005);
}
