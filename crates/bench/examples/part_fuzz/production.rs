//! Synthetic stock and operation sequences for the fabrication suite.
use super::*;
use openkernel_model::{
    extrude, Profile,
    ProfileSide::{Arc, Line},
};

fn cuboid(x: f64, y: f64, z: f64, w: f64, d: f64, h: f64) -> Body {
    block(&Frame::at(Vec3::new(x, y, z)), w, d, h).unwrap()
}

fn round(x: f64, y: f64, z: f64, r: f64, h: f64) -> Body {
    cylinder(&Frame::at(Vec3::new(x, y, z)), r, h).unwrap()
}

fn cut(stock: &Body, tools: &[Body]) -> Body {
    boolean_many(stock, tools, BooleanOp::Subtract, &Default::default()).unwrap()
}

// A constant-thickness strip. Traverse the outside of the left bend
// last. Positive turns in this profile are about the negative Y axis.
fn bent(kind: &str, [w, d, h, r, t, x, q]: [f64; 7]) -> Body {
    let p = |x, z| Vec3::new(x, d / 2., z);
    let line = |x, z| Line { to: p(x, z) };
    let outer = r + t;
    let a = w / 2. - outer;
    let start = p(-a, 0.);
    let left = p(-a, outer);
    let right = p(a, if kind == "zclip" { -r } else { outer });
    let mut sides = match kind {
        "angle" => vec![line(w / 2., 0.), line(w / 2., t), line(-a, t)],
        "channel" => vec![
            line(a, 0.),
            Arc {
                to: p(w / 2., outer),
                centre: right,
                anticlockwise: true,
            },
            line(w / 2., h),
            line(w / 2. - t, h),
            line(w / 2. - t, outer),
            Arc {
                to: p(a, t),
                centre: right,
                anticlockwise: false,
            },
            line(-a, t),
        ],
        "zclip" => vec![
            line(a, 0.),
            Arc {
                to: p(w / 2. - t, -r),
                centre: right,
                anticlockwise: false,
            },
            line(w / 2. - t, -h),
            line(w / 2., -h),
            line(w / 2., -r),
            Arc {
                to: p(a, t),
                centre: right,
                anticlockwise: true,
            },
            line(-a, t),
        ],
        _ => unreachable!(),
    };
    sides.extend([
        Arc {
            to: p(-w / 2. + t, outer),
            centre: left,
            anticlockwise: false,
        },
        line(-w / 2. + t, h),
        line(-w / 2., h),
        line(-w / 2., outer),
        Arc {
            to: start,
            centre: left,
            anticlockwise: true,
        },
    ]);
    let profile = Profile::new(start, -Vec3::Y, &sides).unwrap();
    let strip = extrude(&profile, -Vec3::Y * d).unwrap();
    let tools = [-d / 4., d / 4.].map(|y| round(-a + x, y, -t, t * (1. + q), 3. * t));
    cut(&strip, &tools)
}

pub(super) fn build(kind: &str, args: [f64; 7]) -> Body {
    let [w, d, h, r, x, y, q] = args;
    let drill = |a, b, z| round(a, b, -h, z, 3. * h);
    let plate = || cuboid(0., 0., 0., w, d, h);
    match kind {
        "angle" | "channel" | "zclip" => bent(kind, args),
        "vents" => {
            let mut tools = vec![];
            for j in -1..=1 {
                let c = y * j as f64;
                let p = |u, v| Vec3::new(u, c + v, -h);
                let start = p(-x, -r);
                let profile = Profile::new(
                    start,
                    Vec3::Z,
                    &[
                        Line { to: p(x, -r) },
                        Arc {
                            to: p(x, r),
                            centre: p(x, 0.),
                            anticlockwise: true,
                        },
                        Line { to: p(-x, r) },
                        Arc {
                            to: start,
                            centre: p(-x, 0.),
                            anticlockwise: true,
                        },
                    ],
                )
                .unwrap();
                tools.push(extrude(&profile, Vec3::Z * (3. * h)).unwrap());
            }
            cut(&plate(), &tools)
        }
        "keyway" => {
            let sleeve = subtract(&round(0., 0., 0., w / 2., h), &drill(0., 0., r)).unwrap();
            subtract(&sleeve, &cuboid(x / 2., 0., -h, x, 2. * y, 3. * h)).unwrap()
        }
        "seal" => {
            let mut flange = round(0., 0., 0., w / 2., h);
            let seal = subtract(&round(0., 0., y, x, h), &drill(0., 0., r)).unwrap();
            flange = subtract(&flange, &seal).unwrap();
            cut(
                &flange,
                &[
                    drill(0., 0., r * q),
                    drill(-0.41 * w, 0., w * 0.04),
                    drill(0.41 * w, 0., w * 0.04),
                ],
            )
        }
        "tslot" => {
            let bottom = cuboid(0., 0., y, x, 2. * d, h * 0.4);
            let neck = cuboid(0., 0., y + h * 0.2, r, 2. * d, h);
            let rail = subtract(&plate(), &unite(&bottom, &neck).unwrap()).unwrap();
            cut(
                &rail,
                &[-0.38 * w, 0.38 * w].map(|a| drill(a, 0., w * 0.04)),
            )
        }
        "jaws" => {
            let tools = [
                drill(-x, 0., r),
                drill(x, 0., r),
                drill(0., -d / 4., y),
                drill(0., d / 4., y),
            ];
            cut(&plate(), &tools)
        }
        "cap" => {
            let outside = cone(&Frame::world(), r, r + x, h).unwrap();
            let inside = cone(
                &Frame::at(Vec3::Z * y),
                r - y + x * y / h,
                r - y + x * (1. + y / h),
                h,
            )
            .unwrap();
            subtract(&outside, &inside).unwrap()
        }
        "posts" => {
            let mut part = cuboid(0., 0., 0., w, d, y);
            for a in [-w / 4., w / 4.] {
                let post = cone(&Frame::at(Vec3::new(a, 0., y / 2.)), r, x, h - y / 2.).unwrap();
                part = unite(&part, &post).unwrap();
                part = subtract(&part, &drill(a, 0., q * x)).unwrap();
            }
            part
        }
        "ribs" => {
            let mut part =
                subtract(&plate(), &cuboid(0., 0., r, w - 2. * r, d - 2. * r, h)).unwrap();
            for a in [-w / 5., w / 5.] {
                let rib = cuboid(a, 0., 0.5 * r, x, d - r, y - 0.5 * r);
                part = unite(&part, &rib).unwrap();
            }
            part
        }
        "latch" => {
            let section = [
                (0., 0.),
                (w, 0.),
                (w, h * q),
                (w - x, h),
                (w - x, r),
                (0., r),
            ]
            .map(|(a, z)| Vec3::new(a, d / 2., z));
            let profile = Profile::polygon(-Vec3::Y, &section).unwrap();
            let latch = extrude(&profile, -Vec3::Y * d).unwrap();
            subtract(&latch, &drill(y, 0., d * 0.14)).unwrap()
        }
        _ => panic!("unknown part"),
    }
}
