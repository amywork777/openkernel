//! Narrow offset bores. A missing cut can pass every local topology check.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{boolean, cylinder, mass_properties, BooleanOp::*};
use openkernel_topo::compare;
use std::f64::consts::PI;

fn offset_bore(r: f64) {
    let a = cylinder(&Frame::at(-2. * Vec3::Z), 1., 4.).unwrap();
    let frame = Frame::new(Vec3::new(-2., 0.2, 0.123), Vec3::X, Vec3::Y).unwrap();
    let b = cylinder(&frame, r, 4.).unwrap();
    // Every Y section through B cuts both sides of A in a rectangle with
    // half-width x and half-height z. Substitution y=0.2+r*sin(t) gives
    // dy=z dt, arc length on A is dy/x, and arc length on B is r dt.
    let dt = PI / 512.;
    let (mut common, mut wall_a, mut wall_b, mut moment) = (0., 0., 0., 0.);
    for i in 0..512 {
        let (sin, cos) = (-PI / 2. + (i as f64 + 0.5) * dt).sin_cos();
        let y = 0.2 + r * sin;
        let x = (1. - y * y).sqrt();
        let z = r * cos;
        let dv = 4. * x * z * z * dt;
        common += dv;
        wall_a += 4. * z * z / x * dt;
        wall_b += 4. * r * x * dt;
        moment += y * dv;
    }
    let va = 4. * PI;
    let vb = va * r * r;
    let sa = 10. * PI;
    let sb = 2. * PI * r * (4. + r);
    for (left, right, dv, da) in [
        (&a, &b, va - common, sa - wall_a + wall_b),
        (&b, &a, vb - common, sb - wall_b + wall_a),
    ] {
        for (op, v, s) in [
            (Intersect, common, wall_a + wall_b),
            (Unite, va + vb - common, sa + sb - wall_a - wall_b),
            (Subtract, dv, da),
        ] {
            let result = boolean(left, right, op, &Default::default())
                .unwrap_or_else(|e| panic!("r={r} {op:?}: {e}"));
            let file = openkernel_xt::write_text(&[&result], &Default::default()).unwrap();
            let restored = openkernel_xt::read_text(&file).unwrap().remove(0);
            compare(&result, &restored).unwrap();
            let m = mass_properties(&restored).unwrap();
            assert!(
                (m.volume - v).abs() < 1e-9,
                "r={r} {op:?} expected volume {v}, got {}",
                m.volume
            );
            assert!(
                (m.area - s).abs() < 1e-8,
                "r={r} {op:?} expected area {s}, got {}",
                m.area
            );
            if op == Intersect {
                assert!(
                    m.centre.distance(Vec3::new(0., moment / common, 0.123)) < 1e-7,
                    "{m:?}"
                );
            }
        }
    }
}

#[test]
fn offset_saddles() {
    offset_bore(0.4)
}

#[test]
fn narrow_offset_saddles() {
    offset_bore(0.01);
    offset_bore(0.001);
}
