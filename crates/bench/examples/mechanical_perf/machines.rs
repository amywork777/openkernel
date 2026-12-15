//! Millimetre-scale mechanical cases with independent volume integrals.
use super::{axial, block, drill, extrude, mount, Frame, Profile, Stock, Vec3, PI};
use openkernel_model::ProfileSide::{Arc, Line};

// Six cross-drilled passages through a common gallery. Each
// intersection removes the shared Steinmetz solid just once.
pub(super) fn manifold() -> Stock {
    let blank = block(&Frame::world(), 0.160, 0.056, 0.028).unwrap();
    let r: f64 = 3.5;
    let mut volume = 160. * 56. * 28. - PI * r * r * 160.;
    let mut tools = vec![(
        false,
        drill(Vec3::new(-0.081, 0., 0.014), Vec3::X, r * 0.001, 0.162),
    )];
    for x in [-50., -30., -10., 10., 30., 50.] {
        tools.push((
            false,
            drill(Vec3::new(x, -29., 14.) * 0.001, Vec3::Y, r * 0.001, 0.058),
        ));
        volume -= PI * r * r * 56. - 16. * r.powi(3) / 3.;
        for sign in [-1., 1.] {
            tools.push((
                false,
                drill(
                    Vec3::new(x, sign * 29., 14.) * 0.001,
                    Vec3::Y * (-sign),
                    0.006,
                    0.006,
                ),
            ));
            volume -= PI * (36. - r * r) * 5.;
        }
    }
    for x in [-68., 68.] {
        for y in [-17., 17.] {
            volume -= mount(&mut tools, x, y, 28., 3.25, 5.5, 5.);
        }
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

// Twelve curved vanes. The arc centres are offset from the shaft
// axis, so the blades lean back along the direction of rotation.
pub(super) fn impeller() -> Stock {
    let blank = axial(0., 0., 0., 52., 4.);
    let mut tools = vec![
        (true, axial(0., 0., 3., 14., 17.)),
        (false, axial(0., 0., -1., 6., 22.)),
        (false, axial(0., 0., 16., 9., 5.)),
    ];
    let mut volume = PI * (52. * 52. * 4. + 14. * 14. * 16. - 36. * 16. - 81. * 4.);
    let angle = 0.9;
    for k in 0..12 {
        let (s, c) = (k as f64 * PI / 6.).sin_cos();
        let x = Vec3::new(c, s, 0.) * 0.001;
        let y = Vec3::new(-s, c, 0.) * 0.001;
        let centre = x * 18. + y * 33. + Vec3::Z * 0.003;
        let at = |r: f64, t: f64| centre + x * (r * t.sin()) - y * (r * t.cos());
        let sides = [
            Arc {
                to: at(34., angle),
                centre,
                anticlockwise: true,
            },
            Line { to: at(32., angle) },
            Arc {
                to: at(32., 0.),
                centre,
                anticlockwise: false,
            },
            Line { to: at(34., 0.) },
        ];
        let section = Profile::new(at(34., 0.), Vec3::Z, &sides).unwrap();
        tools.push((true, extrude(&section, Vec3::Z * 0.013).unwrap()));
        volume += 0.5 * angle * (34. * 34. - 32. * 32.) * 12.;
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

// Staggered pin-fin cooler. Every pin penetrates the base by a
// millimetre. The outer two strips carry recessed mounting screws.
pub(super) fn pins() -> Stock {
    let blank = block(&Frame::world(), 0.110, 0.080, 0.006).unwrap();
    let mut volume = 110. * 80. * 6.;
    let mut tools = vec![];
    for i in 0..9 {
        for j in 0..8 {
            let x = (i as f64 - 4.) * 9. + if j % 2 == 0 { -2.25 } else { 2.25 };
            let y = (j as f64 - 3.5) * 10.;
            tools.push((true, axial(x, y, 5., 2.5, 19.)));
            volume += PI * 2.5 * 2.5 * 18.;
        }
    }
    for x in [-48., 48.] {
        for y in [-30., 0., 30.] {
            volume -= mount(&mut tools, x, y, 6., 2.4, 4.5, 2.5);
        }
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}
