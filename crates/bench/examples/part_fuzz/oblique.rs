//! Sloping ends, tilted perforations and near-contact on curved walls.
use super::*;

pub(super) fn build(kind: &str, [w, d, h, r, x, y, q]: [f64; 7]) -> Body {
    let origin = Frame::world();
    let reach = 4. * w.max(d);
    let cut = |body: &Body, z: f64, slope: Vec3, sign: f64| {
        let normal = (Vec3::Z - slope) * sign;
        let frame = Frame::from_z(Vec3::Z * z, normal).unwrap();
        subtract(body, &block(&frame, reach, reach, reach).unwrap()).unwrap()
    };
    let drill = |u: f64, v: f64, slope: f64| {
        let dir = Vec3::new(slope, 0., 1.);
        let frame = Frame::from_z(Vec3::new(u, v, 0.) - dir * w, dir).unwrap();
        cylinder(&frame, r, 4. * w).unwrap()
    };
    match kind {
        "shim" | "seat" => {
            let rise = Vec3::new(x, y, 0.);
            let base = rise.normalized().unwrap() * q;
            let mut stock = cylinder(&origin, w / 2., 2. * w).unwrap();
            if kind == "seat" {
                stock = subtract(&stock, &drill(0., 0., 0.)).unwrap();
            }
            let z = 0.65 * w;
            let lower = cut(&stock, z, base, -1.);
            cut(&lower, z + h, base + rise * (2. / w), 1.)
        }
        "riser" => {
            let ramp = cut(&block(&origin, w, d, 2. * h).unwrap(), h, Vec3::X * q, 1.);
            subtract(&ramp, &drill(x, y, 0.)).unwrap()
        }
        "stand" => {
            let plate = block(&origin, w, d, y).unwrap();
            let boss = cylinder(&Frame::at(Vec3::Z * (0.5 * y)), x, 2. * w).unwrap();
            let clipped = cut(&boss, h, Vec3::X * q, 1.);
            subtract(&unite(&plate, &clipped).unwrap(), &drill(0., 0., 0.)).unwrap()
        }
        "splay" => {
            let mut stock = block(&origin, w, d, h).unwrap();
            for sign in [-1., 1.] {
                stock = subtract(&stock, &drill(sign * x, y, sign * q)).unwrap();
            }
            stock
        }
        "perfs" => {
            let tools = [-1.5, -0.5, 0.5, 1.5].map(|i| drill(x, i * y, q));
            boolean_many(
                &block(&origin, w, d, h).unwrap(),
                &tools,
                BooleanOp::Subtract,
                &Default::default(),
            )
            .unwrap()
        }
        "hood" | "funnel" => {
            let body = cone(&origin, x, x + 0.04 * w, w).unwrap();
            let end = cut(&body, h, Vec3::X * q, 1.);
            if kind == "hood" {
                end
            } else {
                subtract(&end, &drill(0., 0., 0.)).unwrap()
            }
        }
        _ => panic!("unknown part"),
    }
}
