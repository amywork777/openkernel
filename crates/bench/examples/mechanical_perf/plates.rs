//! Patterned parts in millimetres. Stock and tools are loaded from the
//! same STEP files in both kernels before the timed operations.
use super::{axial, blend_edges, block, mount, subtract, Body, Frame, Stock, Vec3, PI};

fn rounded(frame: Frame, w: f64, l: f64, h: f64, r: f64) -> Body {
    let b = block(&frame, w * 0.001, l * 0.001, h * 0.001).unwrap();
    let edges = b
        .edges()
        .filter(|&e| {
            let [a, z] = b.edge_ends(e).unwrap().map(|v| b.position(v));
            (a - z).cross(Vec3::Z).norm() < 1e-10
        })
        .collect::<Vec<_>>();
    blend_edges(&b, &edges, 0.001 * r).unwrap()
}

// Fan grille with two staggered ranks of radial vents. The smaller
// number of inner vents leaves a web between slots at the hub.
pub(super) fn grille() -> Stock {
    let blank = rounded(Frame::world(), 120., 120., 5., 8.);
    let area = |w: f64, l: f64, r: f64| w * l - (4. - PI) * r * r;
    let mut volume = area(120., 120., 8.) * 5.;
    let mut tools = vec![];
    for (count, radius, length, offset) in [(12, 24., 16., 0.), (24, 44., 18., 0.5)] {
        for i in 0..count {
            let angle = (i as f64 + offset) * 2. * PI / count as f64;
            let radial = Vec3::new(angle.cos(), angle.sin(), 0.);
            let frame = Frame::new((radial * radius - Vec3::Z) * 0.001, Vec3::Z, radial).unwrap();
            tools.push((false, rounded(frame, length, 6., 7., 2.5)));
            volume -= area(length, 6., 2.5) * 5.;
        }
    }
    for x in [-50., 50.] {
        for y in [-50., 50.] {
            volume -= mount(&mut tools, x, y, 5., 2.25, 4., 2.);
        }
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

// Six independent stations on a vacuum fixture plate. Each shallow
// circular recess feeds five through ports inside a face seal groove.
pub(super) fn vacuum() -> Stock {
    let blank = block(&Frame::world(), 0.192, 0.132, 0.016).unwrap();
    let mut volume = 192. * 132. * 16.;
    let mut tools = vec![];
    for x in [-60., 0., 60.] {
        for y in [-30., 30.] {
            let groove = subtract(&axial(x, y, 14.5, 24., 3.), &axial(x, y, 14., 21., 4.)).unwrap();
            tools.push((false, groove));
            tools.push((false, axial(x, y, 15., 18., 2.)));
            volume -= PI * ((24. * 24. - 21. * 21.) * 1.5 + 18. * 18.);
            for (dx, dy) in [(0., 0.), (12., 0.), (-12., 0.), (0., 12.), (0., -12.)] {
                tools.push((false, axial(x + dx, y + dy, -1., 1.5, 18.)));
                volume -= PI * 1.5 * 1.5 * 15.;
            }
        }
    }
    for x in [-86., 86.] {
        for y in [-56., 56.] {
            volume -= mount(&mut tools, x, y, 16., 3.25, 5.5, 6.);
        }
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}
