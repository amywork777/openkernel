//! Pole bounds are coordinate singularities, not physical sheet boundaries.
use openkernel_geom::NurbsCurve;
use openkernel_math::Vec3;
use openkernel_model::{mass_properties, revolved_sheet};

#[test]
fn pole_ending_revolutions_keep_physical_boundary_topology_on_readback() {
    for reverse in [false, true] {
        for hemisphere in [false, true] {
            let profile = NurbsCurve::conic(Vec3::ZERO, Vec3::Z, Vec3::X)
                .unwrap()
                .restricted(
                    0.,
                    if hemisphere {
                        std::f64::consts::FRAC_PI_2
                    } else {
                        std::f64::consts::PI
                    },
                )
                .unwrap();
            let profile = if reverse { profile.reversed() } else { profile };
            let body = revolved_sheet(&profile, Vec3::ZERO, Vec3::Z).unwrap();
            for schema in [
                openkernel_step::Schema::Ap214,
                openkernel_step::Schema::Ap242,
            ] {
                let text = openkernel_step::write_text(&body, schema).unwrap();
                let decoded = openkernel_step::read_text(&text).unwrap();
                assert_eq!(decoded.len(), 1);
                let restored = &decoded[0];
                assert!(openkernel_topo::check(restored).is_empty());
                assert_eq!(
                    (
                        restored.faces().count(),
                        restored.edges().count(),
                        restored.vertices().count()
                    ),
                    (1, usize::from(hemisphere), 0)
                );
                assert!(
                    (mass_properties(restored).unwrap().area
                        / mass_properties(&body).unwrap().area
                        - 1.)
                        .abs()
                        < 1e-7
                );
            }
        }
    }
}
