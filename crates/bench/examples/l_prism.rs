//! An L-shaped prism with every edge rounded but its inside one: at each end
//! of that edge two rounds swing about it on part of a torus with no hole.
//!
//! The case is brep-bench's fillet/l-prism-convex-edges: the hexagon (0, 0),
//! (9, 0), (9, 3), (3, 3), (3, 7), (0, 7) raised 5, radius 1. The solid is
//! the prism shrunk by the radius and grown by it again, and its volume and
//! area follow from Steiner's formula.
//!
//! cargo run --release -p openkernel-bench --example l_prism -- OUT_DIR [SCALE]
use openkernel_math::{Point3, Vec3};
use openkernel_model::{blend_edges, extrude, mass_properties, tessellate, FacetOptions, Profile};
use openkernel_step::{write_text, Schema};
use openkernel_topo::{check, EdgeId};
use std::{f64::consts::PI, fs, path::Path, time::Instant};

fn main() {
    let mut args = std::env::args().skip(1);
    let out = args.next().expect("an output directory");
    let scale: f64 = args.next().map_or(1., |s| s.parse().expect("a scale"));
    let out = Path::new(&out);
    fs::create_dir_all(out).unwrap();

    let outline = [(0., 0.), (9., 0.), (9., 3.), (3., 3.), (3., 7.), (0., 7.)];
    let points: Vec<Point3> = (outline.iter())
        .map(|&(x, y)| Point3::new(x * scale, y * scale, 0.))
        .collect();
    let body = extrude(
        &Profile::polygon(Vec3::Z, &points).unwrap(),
        Vec3::Z * (5. * scale),
    )
    .unwrap();
    // Every edge but the upright one at the inside corner.
    let inside = Point3::new(3. * scale, 3. * scale, 0.);
    let edges: Vec<EdgeId> = (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            let upright = (a.z - b.z).abs() > 1e-9 * scale;
            !(upright && (a.x - inside.x).hypot(a.y - inside.y) < 1e-9 * scale)
        })
        .collect();

    let start = Instant::now();
    let result = blend_edges(&body, &edges, scale);
    let seconds = start.elapsed().as_secs_f64();
    let exact_volume = (126. + 187. * PI / 12. + PI * PI / 4.) * scale.powi(3);
    let exact_area = (90. + 33. * PI + PI * PI / 2.) * scale.powi(2);
    println!("l-prism: exact volume={exact_volume:.12} area={exact_area:.12}");
    match result {
        Err(e) => println!("l-prism-rounded: REFUSED ({e}) in {seconds:.3}s"),
        Ok(body) => {
            let problems = check(&body);
            let closed = tessellate(&body, &FacetOptions::new(0.01 * scale, 0.1))
                .map(|m| m.is_closed())
                .unwrap_or(false);
            let (volume, area) = mass_properties(&body)
                .map(|m| (m.volume, m.area))
                .unwrap_or((f64::NAN, f64::NAN));
            println!(
                "l-prism-rounded: OK faces={} edges={} vertices={} check_problems={} \
                 mesh_closed={closed} volume={volume:.12} area={area:.12} in {seconds:.3}s",
                body.faces().count(),
                body.edges().count(),
                body.vertices().count(),
                problems.len(),
            );
            match write_text(&body, Schema::Ap214) {
                Ok(text) => fs::write(out.join("l-prism-rounded.step"), text).unwrap(),
                Err(e) => println!("  STEP export failed: {e}"),
            }
        }
    }
}
