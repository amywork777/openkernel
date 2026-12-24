//! The "teddy bear" round test: three square legs along x, y and z from a
//! shared cube, rounded at the six-edge mixed corner where they meet.
//!
//! The test is Blake Courter's (GrabCAD "Teddy Bear Collection", 2012): legs
//! 2 units long and square, rounds of radius 1. Three of the six edges at
//! the middle vertex are convex and three concave, so the answer depends on
//! which family the kernel lets win, and published kernels differ.
//!
//! cargo run --release -p openkernel-bench --example teddy_bear -- OUT_DIR [SCALE]
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{
    blend_edges, blend_edges_ordered, block, mass_properties, tessellate, unite, Body,
    FacetOptions, MixedOrder,
};
use openkernel_step::{write_text, Schema};
use openkernel_topo::{check, EdgeId};
use std::{fs, path::Path, time::Instant};

/// The unrounded bear: a cube of side `s` at the origin corner and a leg of
/// length `l` along each axis.
fn teddy(s: f64, l: f64) -> Body {
    let h = 0.5 * s;
    let cube = block(&Frame::at(Point3::new(h, h, 0.)), s, s, s).unwrap();
    let x = block(&Frame::at(Point3::new(s + 0.5 * l, h, 0.)), l, s, s).unwrap();
    let y = block(&Frame::at(Point3::new(h, s + 0.5 * l, 0.)), s, l, s).unwrap();
    let z = block(&Frame::at(Point3::new(h, h, s)), s, s, l).unwrap();
    let body = unite(&cube, &x).unwrap();
    let body = unite(&body, &y).unwrap();
    unite(&body, &z).unwrap()
}

/// The edges at the middle vertex, split by which way they leave it: the
/// convex ones run out along the legs and the concave ones back into the cube.
fn middle_edges(body: &Body, s: f64) -> (Vec<EdgeId>, Vec<EdgeId>) {
    let middle = Point3::new(s, s, s);
    let near = |p: Point3| (p - middle).norm() < 1e-9 * s;
    let (mut convex, mut concave) = (vec![], vec![]);
    for e in body.edges() {
        let Some([a, b]) = body.edge_ends(e) else {
            continue;
        };
        let (pa, pb) = (body.position(a), body.position(b));
        let other = if near(pa) {
            pb
        } else if near(pb) {
            pa
        } else {
            continue;
        };
        let d = other - middle;
        if d.dot(Vec3::new(1., 1., 1.)) > 0. {
            convex.push(e);
        } else {
            concave.push(e);
        }
    }
    (convex, concave)
}

fn report(name: &str, out: &Path, result: Result<Body, String>, seconds: f64) {
    match result {
        Err(e) => println!("{name}: REFUSED ({e}) in {seconds:.3}s"),
        Ok(body) => {
            let problems = check(&body);
            let solids = body.regions().filter(|&r| body.region(r).solid).count();
            let closed = tessellate(&body, &FacetOptions::new(0.01, 0.1))
                .map(|m| m.is_closed())
                .unwrap_or(false);
            let (volume, area) = mass_properties(&body)
                .map(|m| (m.volume, m.area))
                .unwrap_or((f64::NAN, f64::NAN));
            println!(
                "{name}: OK faces={} edges={} vertices={} solids={solids} check_problems={} \
                 mesh_closed={closed} volume={volume:.12} area={area:.12} in {seconds:.3}s",
                body.faces().count(),
                body.edges().count(),
                body.vertices().count(),
                problems.len(),
            );
            for p in problems.iter().take(5) {
                println!("  problem: {p:?}");
            }
            match write_text(&body, Schema::Ap214) {
                Ok(text) => fs::write(out.join(format!("{name}.step")), text).unwrap(),
                Err(e) => println!("  STEP export failed: {e}"),
            }
        }
    }
}

fn attempt(name: &str, out: &Path, run: impl FnOnce() -> Result<Body, String>) {
    let start = Instant::now();
    let result = run();
    report(name, out, result, start.elapsed().as_secs_f64());
}

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("an output directory");
    let scale: f64 = args.next().map_or(1., |s| s.parse().expect("a scale"));
    let out = Path::new(&out);
    fs::create_dir_all(out).unwrap();
    let (s, l, r) = (2. * scale, 2. * scale, scale);
    let body = teddy(s, l);
    let (convex, concave) = middle_edges(&body, s);
    println!(
        "teddy: faces={} edges={} vertices={} convex_at_middle={} concave_at_middle={}",
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
        convex.len(),
        concave.len()
    );
    report("teddy-unrounded", out, Ok(body.clone()), 0.);
    let all: Vec<EdgeId> = convex.iter().chain(&concave).copied().collect();
    let text = |e: openkernel_model::BlendError| e.to_string();

    attempt("teddy-all-six", out, || {
        blend_edges(&body, &all, r).map_err(text)
    });
    attempt("teddy-female-convex-first", out, || {
        blend_edges_ordered(&body, &all, r, MixedOrder::ConvexFirst).map_err(text)
    });
    attempt("teddy-male-concave-first", out, || {
        blend_edges_ordered(&body, &all, r, MixedOrder::ConcaveFirst).map_err(text)
    });
    attempt("teddy-convex-only", out, || {
        blend_edges(&body, &convex, r).map_err(text)
    });
    attempt("teddy-concave-only", out, || {
        blend_edges(&body, &concave, r).map_err(text)
    });
    // The two orders a user can ask for by hand. The second step has to find
    // its edges again on the first step's result, which is what a history
    // based modeller does; here every sharp edge left near the middle is
    // taken, since that is what the remaining family has become.
    for (name, first) in [
        ("teddy-convex-then-concave", &convex),
        ("teddy-concave-then-convex", &concave),
    ] {
        attempt(name, out, || {
            let once = blend_edges(&body, first, r).map_err(text)?;
            let rest = sharp_near_middle(&once, s, r);
            if rest.is_empty() {
                return Err("no sharp edges left near the middle".into());
            }
            blend_edges(&once, &rest, r)
                .map_err(|e| format!("second step, {} edges: {e}", rest.len()))
        });
    }
}

/// Edges whose two faces do not meet smoothly and which pass within `2 r`
/// of the middle vertex.
fn sharp_near_middle(body: &Body, s: f64, r: f64) -> Vec<EdgeId> {
    let middle = Point3::new(s, s, s);
    body.edges()
        .filter(|&e| {
            let (Some(span), Some((curve, _))) = (body.edge_interval(e), body.edge_curve(e)) else {
                return false;
            };
            let close =
                (0..=8).any(|i| (curve.point(span.at(i as f64 / 8.)) - middle).norm() < 2. * r);
            let mid = curve.point(span.at(0.5));
            let normals: Vec<Vec3> = body
                .faces_of_edge(e)
                .into_iter()
                .filter_map(|f| {
                    let surface = body.surface(body.face(f).surface?);
                    surface.def.as_basic()?.normal_near(mid)
                })
                .collect();
            close && normals.len() == 2 && normals[0].cross(normals[1]).norm() > 1e-6
        })
        .collect()
}
