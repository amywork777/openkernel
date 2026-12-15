//! Metamorphic tests of overlapping solids. None of the checks relies
//! on knowing the topology chosen for an individual intersection.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, copy_under, intersect, mass_properties, subtract, unite, Body};

#[test]
fn tilted_box_pairs_obey_volume_and_first_moment_identities() {
    let mut seed = 0x8923_4a59u32;
    let mut draw = || {
        seed ^= seed << 13;
        seed ^= seed >> 17;
        seed ^= seed << 5;
        f64::from(seed) / f64::from(u32::MAX)
    };
    let mass = |body: &Body| {
        assert!(openkernel_topo::check(body).is_empty());
        let m = mass_properties(body).unwrap();
        (m.volume, m.centre * m.volume)
    };
    for i in 0..24 {
        let s = [0.01, 1., 100.][i % 3];
        let width = if i % 4 == 0 { 0.03 } else { 1. + draw() };
        let a = block(&Frame::world(), s * width, 2. * s, 1.5 * s).unwrap();
        let b = block(
            &Frame::at(Vec3::new(0.25, -0.23, -0.16) * s),
            1.8 * s,
            1.45 * s,
            1.69 * s,
        )
        .unwrap();
        let centre = Vec3::Z * (0.75 * s);
        let tilt =
            Transform::rotation(centre, Vec3::new(draw(), draw(), draw()), 0.1 + draw()).unwrap();
        let b = copy_under(&b, &tilt);
        let (va, ma) = mass(&a);
        let (vb, mb) = mass(&b);
        let (vi, mi) = mass(&intersect(&a, &b).unwrap());
        let (vu, mu) = mass(&unite(&a, &b).unwrap());
        let (vd, md) = mass(&subtract(&a, &b).unwrap());
        let tol = 1e-8 * (va + vb);
        assert!(
            (vi + vu - va - vb).abs() < tol && (vi + vd - va).abs() < tol,
            "volumes {i}"
        );
        assert!(
            (mi + mu - ma - mb).norm() < tol * s && (mi + md - ma).norm() < tol * s,
            "moments {i}"
        );
        let shift = Vec3::new(13., -18., 4.) * s.min(10.);
        let moved = Transform::translation(shift);
        let (vt, mt) = mass(&intersect(&copy_under(&b, &moved), &copy_under(&a, &moved)).unwrap());
        assert!(
            (vt - vi).abs() < tol && (mt - shift * vt - mi).norm() < tol * s,
            "translated swap {i}"
        );
    }
}
