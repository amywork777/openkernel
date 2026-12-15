//! Matching deep housing and shallow cover, in their local pull directions.
//! Dimensions are in millimetres until the model boundary.
use super::{axial, Body, Frame, Profile, Stock, Vec3, PI};
use openkernel_model::{cone, extrude, intersect};

// Each pair of opposite walls has a trapezoidal section. Extend the
// second pair past the first to avoid coincident tool caps.
fn drafted(origin: Vec3, w: f64, l: f64, height: f64, slope: f64) -> Body {
    let wedge = |across: Vec3, width: f64, extra: f64| {
        let way = across.cross(Vec3::Z);
        let point = |side: f64, z: f64| {
            (origin - way * 100. + across * (side * (width / 2. + z * slope)) + Vec3::Z * z) * 0.001
        };
        let profile = Profile::polygon(
            way,
            &[
                point(-1., -extra),
                point(1., -extra),
                point(1., height + extra),
                point(-1., height + extra),
            ],
        )
        .unwrap();
        extrude(&profile, way * 0.2).unwrap()
    };
    intersect(&wedge(Vec3::X, w, 0.), &wedge(Vec3::Y, l, 0.25)).unwrap()
}

// Exact integral of the product of the two linear section dimensions.
fn volume(w: f64, l: f64, h: f64, s: f64) -> f64 {
    h * (w * l + (w + l) * s * h + 4. * (s * h).powi(2) / 3.)
}

pub(super) fn stock(cover: bool) -> Stock {
    let (height, floor, rib_height, thickness) = if cover {
        (9., 1.6, 4., 1.)
    } else {
        (30., 2., 8., 1.2)
    };
    let slope = 1.5_f64.to_radians().tan();
    let (w, l) = (120. - 2. * height * slope, 80. - 2. * height * slope);
    let blank = drafted(Vec3::ZERO, w, l, height, slope);
    let inset = 2. * (floor - floor * slope);
    let inner = drafted(
        Vec3::Z * floor,
        w - inset,
        l - inset,
        height - floor + 1.,
        slope,
    );
    let mut tools = vec![(false, inner)];
    let mut total =
        volume(w, l, height, slope) - volume(w - inset, l - inset, height - floor, slope);

    // The ribs start half a millimetre inside the floor and narrow
    // toward the tip. A grid crossing counts only once in the union.
    let taper = -0.75_f64.to_radians().tan();
    let mut rib = |x: f64, y: f64, a: f64, b: f64| {
        let p = Vec3::new(x, y, floor - 0.5);
        tools.push((
            true,
            drafted(p, a - taper, b - taper, rib_height + 0.5, taper),
        ));
        total += volume(a, b, rib_height, taper);
    };
    for x in [-30., -10., 10., 30.] {
        rib(x, 0., thickness, 62.);
    }
    for y in [-18., 18.] {
        rib(0., y, 92., thickness);
    }
    total -= 8. * volume(thickness, thickness, rib_height, taper);

    // Four drafted screw bosses. The cover has clearance holes, the
    // housing has smaller blind bores that stop at the floor.
    for x in [-48., 48.] {
        for y in [-29., 29.] {
            let h = height - floor;
            let base = 4.;
            let tip = base + h * taper;
            let frame = Frame::at(Vec3::new(x, y, floor - 0.5) * 0.001);
            let boss = cone(
                &frame,
                (base - 0.5 * taper) * 0.001,
                tip * 0.001,
                (h + 0.5) * 0.001,
            )
            .unwrap();
            tools.push((true, boss));
            total += PI * h * (base * base + base * tip + tip * tip) / 3.;
            let (start, r) = if cover { (-1., 1.8) } else { (floor, 1.25) };
            tools.push((false, axial(x, y, start, r, height + 2.)));
            total -= PI * r * r * (height - start.max(0.));
        }
    }
    Stock {
        blank,
        tools,
        volume: total * 1e-9,
    }
}
