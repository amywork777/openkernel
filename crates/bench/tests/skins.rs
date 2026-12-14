//! Closed inward offsets around a ball, ring and tapered blank.
//! Keep the mass oracle independent of surface/face assembly order.
use openkernel_corpus::mesh::measure_closed;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cone, mass_properties, sphere, subtract, tessellate, torus, FacetOptions};
use openkernel_topo::{check, compare, Body};
use std::f64::consts::PI;

fn verify(wall: &Body, area: f64, volume: f64, centre: Vec3, euler: i64) {
    assert!(check(wall).is_empty());
    assert_eq!(wall.census().regions, 3);
    let xt = openkernel_xt::write_text(&[wall], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(wall, &copy).unwrap();
    let file = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
    let step = openkernel_step::read_text(&file).unwrap();
    assert_eq!(step.len(), 1);
    for b in [wall, &copy, &step[0]] {
        let m = mass_properties(b).unwrap();
        assert!((m.volume - volume).abs() < 1e-8, "{m:?}, volume {volume}");
        assert!((m.area - area).abs() < 1e-8, "{m:?}, area {area}");
        assert!(m.centre.distance(centre) < 1e-8, "{m:?}, centre {centre:?}");
    }
    let m = tessellate(&step[0], &FacetOptions::new(0.002, 0.12)).unwrap();
    let tris: Vec<_> = m.triangles.iter().map(|t| t.map(|i| i as usize)).collect();
    let stats = measure_closed(&m.points, &tris).unwrap();
    assert_eq!(stats.euler, euler);
    assert!(
        (stats.signed_volume / volume - 1.).abs() < 0.01,
        "{stats:?}, volume {volume}"
    );
}

#[test]
fn hollow_ring() {
    let f = Frame::at(Vec3::new(2., -3., 4.));
    let a = torus(&f, 3., 1.).unwrap();
    let b = torus(&f, 3., 0.75).unwrap();
    verify(
        &subtract(&a, &b).unwrap(),
        12. * PI * PI * 1.75,
        6. * PI * PI * (1. - 0.75 * 0.75),
        Vec3::new(2., -3., 4.),
        0,
    );
}

#[test]
fn hollow_ball() {
    let f = Frame::at(Vec3::new(2., -3., 4.));
    let a = sphere(&f, 2.).unwrap();
    let b = sphere(&f, 1.5).unwrap();
    verify(
        &subtract(&a, &b).unwrap(),
        4. * PI * (4. + 2.25),
        4. * PI / 3. * (8. - 3.375),
        Vec3::new(2., -3., 4.),
        4,
    );
}

#[test]
fn hollow_frustum() {
    // The meridian 4r+3z=20 moves in by 1/2 when its RHS is
    // reduced by 5/2. Moving each cap by 1/2 then gives r=4 and
    // r=7/4 at z=1/2 and z=7/2.
    for (base, top, low, high) in [(5., 2., 4., 1.75), (2., 5., 1.75, 4.)] {
        let a = cone(&Frame::world(), base, top, 4.).unwrap();
        let b = cone(&Frame::at(Vec3::Z * 0.5), low, high, 3.).unwrap();
        let integral = |a: f64, b: f64, h: f64| {
            let v = PI * h * (a * a + a * b + b * b) / 3.;
            let area = PI * (a * a + b * b + (a + b) * (a - b).hypot(h));
            let moment = PI * h * h * (a * a + 2. * a * b + 3. * b * b) / 12.;
            (v, area, moment)
        };
        let (v, a0, m) = integral(base, top, 4.);
        let (w, a1, n) = integral(low, high, 3.);
        verify(
            &subtract(&a, &b).unwrap(),
            a0 + a1,
            v - w,
            Vec3::Z * ((m - n - 0.5 * w) / (v - w)),
            4,
        );
    }
}
