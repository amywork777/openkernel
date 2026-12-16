use openkernel_math::{Frame, Vec3};
use openkernel_model::{cylinder, intersect, mass_properties, sphere, subtract};
use openkernel_topo::check;
#[test]
fn curved_sphere_trims_are_independent_of_the_pole_axis() {
    for (radius, bore, x, y) in [
        (
            0.06774119436868188,
            0.007358944885826078,
            0.0013341926950343366,
            -0.007209240538772749,
        ),
        (
            0.0631247671557984,
            0.0102705806902469,
            -0.002276982453523802,
            0.010083613739343337,
        ),
    ] {
        let cutter =
            cylinder(&Frame::at(Vec3::new(x, y, -2. * radius)), bore, 4. * radius).unwrap();
        let mut reference: Option<f64> = None;
        for axis in [Vec3::Z, Vec3::X, Vec3::Y] {
            let ball = sphere(&Frame::from_z(Vec3::ZERO, axis).unwrap(), radius).unwrap();
            let common = intersect(&ball, &cutter).unwrap();
            let rest = subtract(&ball, &cutter).unwrap();
            assert_eq!(check(&common), []);
            assert_eq!(check(&rest), []);
            let v = mass_properties(&common).unwrap().volume;
            let left = mass_properties(&rest).unwrap().volume;
            let full = 4. * std::f64::consts::PI * radius.powi(3) / 3.;
            assert!(((v + left) / full - 1.).abs() < 1e-8);
            if let Some(old) = reference {
                assert!((v / old - 1.).abs() < 1e-8);
            }
            reference = Some(v);
        }
    }
}
