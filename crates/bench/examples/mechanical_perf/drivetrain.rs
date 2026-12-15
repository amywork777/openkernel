//! Machined parts in millimetres. Both kernels cut identical STEP stock.
use super::{axial, blend_edges, block, drill, mount, Frame, Stock, Vec3, PI};

// Round the four edges parallel to the pin before milling the fork.
// The cut removes both rounded corners at the nose across the gap.
pub(super) fn clevis() -> Stock {
    let bar = block(&Frame::world(), 0.096, 0.048, 0.038).unwrap();
    let edges = bar
        .edges()
        .filter(|&e| {
            let [a, b] = bar.edge_ends(e).unwrap().map(|v| bar.position(v));
            (a - b).cross(Vec3::Y).norm() < 1e-10
        })
        .collect::<Vec<_>>();
    let blank = blend_edges(&bar, &edges, 0.007).unwrap();
    let corner = (1. - PI / 4.) * 49.;
    let mut volume = (96. * 38. - 4. * corner) * 48. - (60. * 38. - 2. * corner) * 24.;
    let slot = block(
        &Frame::at(Vec3::new(0.020, 0., -0.001)),
        0.064,
        0.024,
        0.040,
    )
    .unwrap();
    let mut tools = vec![(false, slot)];
    let cross = |y: f64, r: f64, h: f64| {
        drill(
            Vec3::new(29., y, 19.) * 0.001,
            Vec3::Y,
            r * 0.001,
            h * 0.001,
        )
    };
    tools.push((false, cross(-25., 8., 50.)));
    tools.push((false, cross(-25., 11., 4.)));
    tools.push((false, cross(21., 11., 4.)));
    volume -= PI * (64. * 18. + 121. * 6.);
    for y in [-13., 13.] {
        volume -= mount(&mut tools, -34., y, 38., 3.25, 5.5, 6.);
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

// A clamp hub with a keyed bore, six recessed fasteners and 24
// axial scallops. The drill axes are on the outer cylinder.
pub(super) fn coupling() -> Stock {
    let (outer, bore, height) = (38_f64, 12_f64, 32.);
    let blank = axial(0., 0., 0., outer, height);
    let mut tools = vec![(false, axial(0., 0., -1., bore, height + 2.))];
    let key = block(
        &Frame::at(Vec3::new(0.008, 0., -0.001)),
        0.016,
        0.008,
        0.034,
    )
    .unwrap();
    tools.push((false, key));
    // Area of the key slot outside the existing cylindrical bore.
    let half = 4.;
    let overlap = half * (bore * bore - half * half).sqrt() + bore * bore * (half / bore).asin();
    let mut volume = (PI * (outer * outer - bore * bore) - (16. * 8. - overlap)) * height;
    for i in 0..6 {
        let (s, c) = ((i as f64 + 0.5) * PI / 3.).sin_cos();
        volume -= mount(&mut tools, 25. * c, 25. * s, height, 3.25, 5.5, 6.);
    }
    // Each scallop removes two circular segments on opposite sides
    // of the common chord of the cutter and blank.
    let r = 2.5;
    let d = r * r / (2. * outer);
    let segment = |radius: f64, x: f64| {
        radius * radius * (x / radius).acos() - x * (radius * radius - x * x).sqrt()
    };
    let area = segment(outer, outer - d) + segment(r, d);
    for i in 0..24 {
        let (s, c) = ((i as f64 + 0.5) * PI / 12.).sin_cos();
        tools.push((false, axial(outer * c, outer * s, -1., r, height + 2.)));
        volume -= height * area;
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}
