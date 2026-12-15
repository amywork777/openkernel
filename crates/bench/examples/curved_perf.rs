//! OpenKernel half of the matched curved-part comparisons.
mod common;
use common::{properties, reload, verify};
use openkernel_bench::panel::panel;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, block, hollow, tessellate, Body, FacetOptions};
use std::{env, f64::consts::PI, fs, hint::black_box, path::Path, time::Instant};

fn sample<T>(task: &str, mut op: impl FnMut() -> T, check: impl Fn(&T)) {
    for i in 0..6 {
        let start = Instant::now();
        let value = black_box(op());
        let ns = start.elapsed().as_nanos();
        check(&value);
        if i != 0 {
            println!("{task} {ns}");
        }
    }
}

fn feature(dir: &Path, case: &str) -> Body {
    // Electronics enclosure, 120 x 80 x 30 mm, 6 mm outside radius.
    let blank = block(&Frame::world(), 0.12, 0.08, 0.03).unwrap();
    let r: f64 = 0.006;
    let (result, volume) = if case == "fillet" {
        let b = reload(&blank, dir, "input.step");
        let edges: Vec<_> = b.edges().collect();
        assert_eq!(edges.len(), 12);
        let apply = || blend_edges(&b, &edges, r).unwrap();
        let result = apply();
        let expected = properties(&result);
        sample("feature", apply, |b| verify(b, expected));
        // Core plus face slabs, quarter cylinders and eight octants.
        let (x, y, z) = (0.12 - 2. * r, 0.08 - 2. * r, 0.03 - 2. * r);
        (
            result,
            x * y * z
                + 2. * r * (x * y + y * z + x * z)
                + PI * r * r * (x + y + z)
                + 4. * PI * r.powi(3) / 3.,
        )
    } else {
        let vertical: Vec<_> = blank
            .edges()
            .filter(|&e| {
                let [a, b] = blank.edge_ends(e).unwrap();
                (blank.position(a) - blank.position(b))
                    .cross(Vec3::Z)
                    .norm()
                    < 1e-10
            })
            .collect();
        assert_eq!(vertical.len(), 4);
        let rounded = blend_edges(&blank, &vertical, r).unwrap();
        let b = reload(&rounded, dir, "input.step");
        let top: Vec<_> = b
            .faces()
            .filter(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
            .collect();
        assert_eq!(top.len(), 1);
        let wall = 0.002;
        let apply = || hollow(&b, wall, &top).unwrap();
        let result = apply();
        let expected = properties(&result);
        sample("feature", apply, |b| verify(b, expected));
        let area = |t: f64| (0.12 - 2. * t) * (0.08 - 2. * t) - (4. - PI) * (r - t).powi(2);
        (result, area(0.) * 0.03 - area(wall) * (0.03 - wall))
    };
    assert!((properties(&result)[0] - volume).abs() < 1e-11);
    result
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let dir = Path::new(&args[2]);
    let (solid, chord) = match args[1].as_str() {
        case @ ("fillet" | "tray") => (feature(dir, case), 0.00005),
        grid => (panel(grid.parse().unwrap(), true), 0.0005),
    };
    let b = reload(&solid, dir, "result.step");
    let expected = properties(&b);
    let text = fs::read_to_string(dir.join("result.step")).unwrap();
    sample(
        "read",
        || openkernel_step::read_text(&text).unwrap(),
        |parts| {
            assert_eq!(parts.len(), 1);
            verify(&parts[0], expected);
        },
    );
    let opts = FacetOptions::new(chord, 0.2);
    println!("faces {} {chord}", b.census().faces);
    sample(
        "mesh",
        || tessellate(&b, &opts).unwrap(),
        |mesh| {
            assert!(mesh.is_closed() && (mesh.volume() / expected[0] - 1.).abs() < 0.01);
            println!("triangles {}", mesh.triangles.len());
        },
    );
}
