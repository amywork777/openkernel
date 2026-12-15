//! Independent geometric checks for chains of Boolean operations.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, boolean_many, cone, cylinder, intersect, mass_properties, subtract, unite, Body,
    BooleanOp, MassProperties,
};
use std::f64::consts::PI;

fn measure(body: &Body) -> MassProperties {
    let faults = openkernel_topo::check(body);
    assert!(faults.is_empty(), "{faults:?}");
    mass_properties(body).unwrap()
}

#[test]
fn repeated_countersinks_meet_the_bores_at_the_included_angle() {
    let stock = block(&Frame::world(), 12., 5., 3.).unwrap();
    let (r, mouth) = (0.5, 1.);
    for angle in [82_f64, 90., 120.] {
        let slope = (angle.to_radians() / 2.).tan();
        let depth = (mouth - r) / slope;
        let mut tools = Vec::new();
        for x in [-4., 0., 4.] {
            let at = |z| Frame::at(Vec3::new(x, 0., z));
            tools.push(cylinder(&at(-1.), r, 5.).unwrap());
            // The intersection, not a cap, sets the bore's upper rim.
            tools.push(
                cone(
                    &at(3. - mouth / slope),
                    0.,
                    mouth + slope,
                    1. + mouth / slope,
                )
                .unwrap(),
            );
        }
        let batch = boolean_many(&stock, &tools, BooleanOp::Subtract, &Default::default()).unwrap();
        let reversed = tools
            .iter()
            .rev()
            .fold(stock.clone(), |s, t| subtract(&s, t).unwrap());
        let wall = 3. - depth;
        let removed = PI * (r * r * wall + depth * (r * r + r * mouth + mouth * mouth) / 3.);
        let slant = depth.hypot(mouth - r);
        let added = PI * (2. * r * wall + (r + mouth) * slant - r * r - mouth * mouth);
        for result in [&batch, &reversed] {
            let m = measure(result);
            assert!(
                (m.volume - (180. - 3. * removed)).abs() < 1e-8,
                "{angle} {m:?}"
            );
            assert!((m.area - (222. + 3. * added)).abs() < 1e-8, "{angle} {m:?}");
            assert!(m.centre.x.hypot(m.centre.y) < 1e-10);
        }
    }
}

#[test]
fn a_thin_partition_rejoins_with_the_original_inertia() {
    for thickness in [1., 0.01, 0.0001] {
        let sheet = block(&Frame::at(Vec3::new(80., -60., 10.)), 80., 4., thickness).unwrap();
        let tool = block(&Frame::at(Vec3::new(84., -60., 9.)), 2., 6., 3.).unwrap();
        let strip = intersect(&sheet, &tool).unwrap();
        let ends = subtract(&sheet, &tool).unwrap();
        let a = measure(&strip);
        let b = measure(&ends);
        let joined = measure(&unite(&strip, &ends).unwrap());
        let original = measure(&sheet);
        let volume = 320. * thickness;
        assert!((a.volume - 8. * thickness).abs() < 1e-9 * volume);
        assert!((a.volume + b.volume - volume).abs() < 1e-9 * volume);
        assert!((joined.volume - volume).abs() < 1e-9 * volume);
        assert!((joined.area - original.area).abs() < 1e-8);
        assert!(joined.centre.distance(original.centre) < 1e-8);
        for i in 0..3 {
            let expected = original.inertia[i][i];
            assert!((joined.inertia[i][i] - expected).abs() < 1e-8 * expected);
        }
    }
}

#[test]
fn a_short_countersink_keeps_the_drill_wall_below_the_flare() {
    // Machined seed 777, case 1. Reducing the inputs to round numbers
    // preserves the spurious classification beyond the cone apex.
    for scale in [0.001, 0.01, 1.] {
        let h = 22. * scale;
        let r = 8. * scale;
        let mouth = 1.1 * r;
        let bore = 0.72 * r;
        let length = 2.5 * scale / (1. - 0.72);
        let at = |z| Frame::at(Vec3::new(-27. * scale, 0., z));
        let drill = cylinder(&at(-h), bore, 3. * h).unwrap();
        let flare = cone(&at(h - length), 0., mouth, 1.1 * length).unwrap();
        let rise = length * (1.1 - 0.72);
        let volume = PI * (3. * h * bore * bore + rise * (mouth - bore) * (mouth + 2. * bore) / 3.);
        for tool in [
            unite(&drill, &flare).unwrap(),
            unite(&flare, &drill).unwrap(),
        ] {
            let m = measure(&tool);
            assert!((m.volume / volume - 1.).abs() < 1e-9);
            assert_eq!(tool.faces().count(), 6);
            assert_eq!(tool.vertices().count(), 0);
        }
    }
}
