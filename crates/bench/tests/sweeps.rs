//! Production sweeps against independently constructed shells and section integrals.
use openkernel_corpus::{mesh::measure_closed, turned};
use openkernel_math::Vec3;
use openkernel_model::{
    extrude, mass_properties, revolve, tessellate, FacetOptions, Profile,
    ProfileSide::{Arc, Line},
};
use openkernel_topo::{check, compare, Body};
use std::f64::consts::PI;

fn verify(b: Body, area: f64, volume: f64, centre: Vec3, euler: i64) {
    assert!(check(&b).is_empty());
    let file = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&file).unwrap().remove(0);
    compare(&b, &xt).unwrap();
    let step = openkernel_step::write_text(&xt, openkernel_step::Schema::Ap214).unwrap();
    let parts = openkernel_step::read_text(&step).unwrap();
    assert_eq!(parts.len(), 1);
    for body in [&b, &xt, &parts[0]] {
        let m = mass_properties(body).unwrap();
        assert!((m.area - area).abs() < 1e-8, "{m:?}");
        assert!((m.volume - volume).abs() < 1e-8, "{m:?}");
        assert!(m.centre.distance(centre) < 1e-8, "{m:?}");
    }
    let mesh = tessellate(&parts[0], &FacetOptions::new(0.005, 0.15)).unwrap();
    let triangles: Vec<_> = mesh
        .triangles
        .iter()
        .map(|tri| tri.map(|i| i as usize))
        .collect();
    let stats = measure_closed(&mesh.points, &triangles).unwrap();
    assert_eq!(stats.euler, euler);
    assert!((stats.signed_volume / volume - 1.).abs() < 0.01);
}
fn xz(x: f64, z: f64) -> Vec3 {
    Vec3::new(x, 0., z)
}
#[test]
fn revolve_profiles_in_both_axis_directions() {
    let line = |x, z| Line { to: xz(x, z) };
    let arc = |x, z, r, h, anticlockwise| Arc {
        to: xz(x, z),
        centre: xz(r, h),
        anticlockwise,
    };
    let cases = [
        (
            turned::rounded_cup(),
            2,
            vec![
                line(2.5, 0.),
                arc(4., 1.5, 2.5, 1.5, true),
                line(4., 5.),
                line(3., 5.),
                line(3., 1.5),
                arc(2.5, 1., 2.5, 1.5, false),
                line(0., 1.),
                line(0., 0.),
            ],
        ),
        (
            turned::filleted_boss(),
            2,
            vec![
                line(5., 0.),
                line(5., 2.),
                line(3., 2.),
                arc(2., 3., 3., 3., false),
                line(2., 6.),
                line(0., 6.),
                line(0., 0.),
            ],
        ),
        (
            turned::rounded_rim(),
            2,
            vec![
                line(3., 0.),
                line(3., 3.),
                arc(2., 4., 2., 3., true),
                line(0., 4.),
                line(0., 0.),
            ],
        ),
        (
            turned::tube(),
            0,
            vec![line(3., 0.), line(3., 4.), line(2., 4.), line(2., 0.)],
        ),
    ];
    for (reference, euler, sides) in cases {
        let start = if euler == 0 { xz(2., 0.) } else { Vec3::ZERO };
        let profile = Profile::new(start, -Vec3::Y, &sides).unwrap();
        let centre = mass_properties(&reference.body).unwrap().centre;
        for axis in [Vec3::Z, -Vec3::Z] {
            let b = revolve(&profile, Vec3::Z * 0.25, axis).unwrap();
            assert_eq!(b.faces().count(), reference.body.faces().count());
            verify(b, reference.area, reference.volume, centre, euler);
        }
    }
}
#[test]
fn capsule_extruded_in_both_directions() {
    let a = Vec3::X * 2.;
    let h = Vec3::Y;
    let profile = Profile::new(
        -a - h,
        Vec3::Z,
        &[
            Line { to: a - h },
            Arc {
                to: a + h,
                centre: a,
                anticlockwise: true,
            },
            Line { to: -a + h },
            Arc {
                to: -a - h,
                centre: -a,
                anticlockwise: true,
            },
        ],
    )
    .unwrap();
    for height in [3., -3.] {
        let v = Vec3::Z * height;
        verify(
            extrude(&profile, v).unwrap(),
            2. * (8. + PI) + 3. * (8. + 2. * PI),
            3. * (8. + PI),
            v * 0.5,
            2,
        );
    }
}
#[test]
fn sloping_prism_uses_perpendicular_height() {
    let a = Vec3::X * 2.;
    let b = Vec3::Y * 3.;
    let c = Vec3::new(2., -1., 5.);
    for normal in [Vec3::Z, -Vec3::Z] {
        let p = Profile::polygon(normal, &[Vec3::ZERO, a, a + b, b]).unwrap();
        let area = 2. * (a.cross(b).norm() + b.cross(c).norm() + c.cross(a).norm());
        verify(extrude(&p, c).unwrap(), area, 30., (a + b + c) * 0.5, 2);
    }
}
