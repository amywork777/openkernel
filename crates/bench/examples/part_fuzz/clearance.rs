//! Eccentric features with a prescribed minimum ligament.
use super::*;
use openkernel_model::{
    extrude, Profile,
    ProfileSide::{Arc, Line},
};

pub(super) fn build(kind: &str, [w, d, h, r, x, y, q]: [f64; 7]) -> Body {
    let frame = |x, y, z| Frame::at(Vec3::new(x, y, z));
    let axis = |z| frame(0., 0., z);
    let stock = |height| cylinder(&Frame::world(), w / 2., height).unwrap();
    let drill = |x, y, r| cylinder(&frame(x, y, -h), r, 4. * h).unwrap();
    let bore = || drill(x, y, r);
    match kind {
        "eccentric" => subtract(&stock(h), &bore()).unwrap(),
        "miter" => {
            let sleeve = subtract(&stock(2. * h), &bore()).unwrap();
            let end = Frame::from_z(Vec3::Z * h, Vec3::new(q, 0., 1.)).unwrap();
            subtract(&sleeve, &block(&end, 4. * w, 4. * w, 3. * w).unwrap()).unwrap()
        }
        "register" => {
            let base = block(&Frame::world(), w, d, h).unwrap();
            let pocket = cylinder(&axis(q * h), 0.32 * w.min(d), h).unwrap();
            subtract(&subtract(&base, &pocket).unwrap(), &bore()).unwrap()
        }
        "gasket" => {
            let tools = [
                drill(0., 0., 0.2 * w),
                bore(),
                drill(-y, x, r),
                drill(-x, -y, r),
                drill(y, -x, r),
            ];
            boolean_many(&stock(h), &tools, BooleanOp::Subtract, &Default::default()).unwrap()
        }
        "link" => {
            let a = w / 2.;
            let b = d / 2.;
            let p = |x, y| Vec3::new(x, y, 0.);
            let start = p(-a, -b);
            let profile = Profile::new(
                start,
                Vec3::Z,
                &[
                    Line { to: p(a, -b) },
                    Arc {
                        to: p(a, b),
                        centre: p(a, 0.),
                        anticlockwise: true,
                    },
                    Line { to: p(-a, b) },
                    Arc {
                        to: start,
                        centre: p(-a, 0.),
                        anticlockwise: true,
                    },
                ],
            )
            .unwrap();
            let strap = extrude(&profile, Vec3::Z * h).unwrap();
            boolean_many(
                &strap,
                &[drill(a + x, y, r), drill(-a - x, -y, r)],
                BooleanOp::Subtract,
                &Default::default(),
            )
            .unwrap()
        }
        "nozzle" => {
            let shell = cone(&Frame::world(), w / 2., w / 2. + 0.05 * h, h).unwrap();
            subtract(&shell, &bore()).unwrap()
        }
        "standpipe" => {
            let pad = block(&Frame::world(), w, d, h * 0.16).unwrap();
            let top = 0.22 * w.min(d);
            let boss = cone(&axis(0.08 * h), top + 0.04 * h, top, 0.92 * h).unwrap();
            subtract(&unite(&pad, &boss).unwrap(), &bore()).unwrap()
        }
        "button" => {
            let bowl = cone(&axis(0.2 * h), w * 0.4, w * 0.4 + 0.03 * h, h).unwrap();
            let pin = cylinder(&frame(x, y, 0.1 * h), r, 0.75 * h).unwrap();
            unite(&subtract(&stock(h), &bowl).unwrap(), &pin).unwrap()
        }
        _ => panic!("unknown part"),
    }
}
