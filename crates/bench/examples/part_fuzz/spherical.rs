//! Spherical rims near a coordinate pole and ball-ended tools near stock limits.
use super::*;

pub(super) fn build(kind: &str, [w, d, h, r, x, y, q]: [f64; 7]) -> Body {
    let origin = Frame::world();
    let ball = |at, radius| sphere(&Frame::at(at), radius).unwrap();
    let radius = w / 2.;
    let tool = |u, v| ball(Vec3::new(u, v, h + r * (1. - q)), r);
    match kind {
        "dimple" | "stud" => {
            let stock = block(&origin, w, d, h).unwrap();
            let cutter = tool(x, y);
            if kind == "stud" {
                unite(&stock, &cutter).unwrap()
            } else {
                subtract(&stock, &cutter).unwrap()
            }
        }
        "coin" => {
            let tools = [tool(x, y), tool(-y, x), tool(-x, -y), tool(y, -x)];
            boolean_many(
                &cylinder(&origin, radius, h).unwrap(),
                &tools,
                BooleanOp::Subtract,
                &Default::default(),
            )
            .unwrap()
        }
        "crown" | "race" | "shade" | "optic" | "scallop" => {
            let n = Vec3::new(x, y, radius * q).normalized().unwrap();
            let a = radius - h;
            let stock = ball(Vec3::ZERO, radius);
            if matches!(kind, "optic" | "scallop") {
                let distance = a + (r * r - radius * radius + a * a).sqrt();
                let second = ball(n * distance, r);
                return if kind == "optic" {
                    intersect(&stock, &second).unwrap()
                } else {
                    subtract(&stock, &second).unwrap()
                };
            }
            let slab = |lo, hi| {
                block(&Frame::from_z(n * lo, n).unwrap(), 2. * w, 2. * w, hi - lo).unwrap()
            };
            if kind == "crown" {
                return intersect(&stock, &slab(a, w)).unwrap();
            }
            let band = intersect(&stock, &slab(-0.28 * radius, a)).unwrap();
            if kind == "shade" {
                subtract(&band, &ball(Vec3::ZERO, r)).unwrap()
            } else {
                band
            }
        }
        _ => panic!("unknown spherical part"),
    }
}
