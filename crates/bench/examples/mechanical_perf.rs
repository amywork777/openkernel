//! Paired mechanical fixtures. Run through onshape-referee/mechanical_perf.py.
mod common;
#[path = "mechanical_perf/drivetrain.rs"]
mod drivetrain;
#[path = "mechanical_perf/machines.rs"]
mod machines;
#[path = "mechanical_perf/molded.rs"]
mod molded;
#[path = "mechanical_perf/plates.rs"]
mod plates;
use common::{properties, reload, verify};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, hollow, subtract, tessellate, unite, Body, FacetOptions,
    Profile,
};
use openkernel_step as step;
use std::{env, f64::consts::PI, fs, hint::black_box, path::Path, time::Instant};

fn drill(start: Vec3, axis: Vec3, r: f64, h: f64) -> Body {
    cylinder(&Frame::from_z(start, axis).unwrap(), r, h).unwrap()
}

struct Stock {
    blank: Body,
    tools: Vec<(bool, Body)>,
    volume: f64,
}

fn bracket() -> Stock {
    // L extrusion 90 x 60 x 50 mm, 8 mm stock, 3 mm bend radii.
    let section = [
        (0., 0.),
        (90., 0.),
        (90., 8.),
        (8., 8.),
        (8., 60.),
        (0., 60.),
    ]
    .map(|(x, z)| Vec3::new(x, 25., z) * 0.001);
    let profile = Profile::polygon(-Vec3::Y, &section).unwrap();
    let blank = extrude(&profile, -Vec3::Y * 0.05).unwrap();
    let mut tools = vec![];
    for y in [-0.015, 0.015] {
        for x in [0.028, 0.074] {
            tools.push((
                false,
                drill(Vec3::new(x, y, -0.002), Vec3::Z, 0.0035, 0.012),
            ));
        }
        tools.push((
            false,
            drill(Vec3::new(-0.002, y, 0.043), Vec3::X, 0.0035, 0.012),
        ));
    }
    // Five convex rounds remove material, the inside round adds it.
    let area = 8. * (90. + 60. - 8.) - 4. * (1. - PI / 4.) * 9.;
    let volume = (area * 50. - 6. * PI * 3.5 * 3.5 * 8.) * 1e-9;
    Stock {
        blank,
        tools,
        volume,
    }
}

fn housing(vented: bool) -> Stock {
    let b = block(&Frame::world(), 0.12, 0.08, 0.03).unwrap();
    let upright: Vec<_> = b
        .edges()
        .filter(|&e| {
            let [a, c] = b.edge_ends(e).unwrap();
            (b.position(a) - b.position(c)).cross(Vec3::Z).norm() < 1e-10
        })
        .collect();
    let blank = blend_edges(&b, &upright, 0.006).unwrap();
    let mut tools = vec![];
    let area = |t: f64| (120. - 2. * t) * (80. - 2. * t) - (4. - PI) * (6. - t).powi(2);
    let mut volume = area(0.) * 30. - area(2.) * 28.;
    // Four bosses overlap the floor by one millimetre. Through bores
    // pass through the whole boss and the 2 mm floor.
    for x in [-0.048, 0.048] {
        for y in [-0.028, 0.028] {
            tools.push((true, drill(Vec3::new(x, y, 0.001), Vec3::Z, 0.005, 0.009)));
            tools.push((
                false,
                drill(Vec3::new(x, y, -0.001), Vec3::Z, 0.0016, 0.012),
            ));
            volume += PI * (25. * 8. - 1.6 * 1.6 * 10.);
        }
    }
    tools.push((
        false,
        drill(Vec3::new(0.055, 0., 0.016), Vec3::X, 0.004, 0.01),
    ));
    volume -= PI * 16. * 2.;
    if vented {
        for i in 0..8 {
            for j in 0..4 {
                let p = Vec3::new((i as f64 - 3.5) * 0.009, (j as f64 - 1.5) * 0.009, -0.001);
                tools.push((false, drill(p, Vec3::Z, 0.002, 0.004)));
                volume -= PI * 4. * 2.;
            }
        }
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

// All dimensions in these two fixtures are in millimetres.
fn axial(x: f64, y: f64, z: f64, r: f64, h: f64) -> Body {
    drill(Vec3::new(x, y, z) * 0.001, Vec3::Z, r * 0.001, h * 0.001)
}

// Recessed seats on the upper surface, through-drills from below.
fn mount(
    tools: &mut Vec<(bool, Body)>,
    x: f64,
    y: f64,
    thickness: f64,
    r: f64,
    seat: f64,
    depth: f64,
) -> f64 {
    tools.push((false, axial(x, y, -1., r, thickness + 2.)));
    tools.push((false, axial(x, y, thickness - depth, seat, depth + 1.)));
    PI * (r * r * (thickness - depth) + seat * seat * depth)
}

fn adapter() -> Stock {
    // Flanged boss with stepped bore, face seal and six bolt seats.
    let blank = axial(0., 0., 0., 48., 10.);
    let mut tools = vec![
        (true, axial(0., 0., 9., 26., 13.)),
        (false, axial(0., 0., -1., 16., 24.)),
        (false, axial(0., 0., 18., 20., 5.)),
    ];
    let seal = subtract(&axial(0., 0., -1., 30., 2.5), &axial(0., 0., -2., 27., 5.)).unwrap();
    tools.push((false, seal));
    let mut volume = PI
        * (48. * 48. * 10. + 26. * 26. * 12.
            - 16. * 16. * 18.
            - 20. * 20. * 4.
            - (30. * 30. - 27. * 27.) * 1.5);
    for i in 0..6 {
        let (sin, cos) = (i as f64 * PI / 3.).sin_cos();
        volume -= mount(&mut tools, 38. * cos, 38. * sin, 10., 3.25, 5.25, 4.);
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

fn heatsink() -> Stock {
    // Extruded comb. Leave a mounting rail beyond the fins on each side.
    let mut profile = vec![(-50., 0.), (50., 0.), (50., 6.)];
    for i in (-5..=5).rev() {
        let x = i as f64 * 7.5;
        profile.extend([(x + 1., 6.), (x + 1., 31.), (x - 1., 31.), (x - 1., 6.)]);
    }
    profile.push((-50., 6.));
    let points: Vec<_> = profile
        .into_iter()
        .map(|(x, z)| Vec3::new(x, 35., z) * 0.001)
        .collect();
    let section = Profile::polygon(-Vec3::Y, &points).unwrap();
    let blank = extrude(&section, -Vec3::Y * 0.07).unwrap();
    let mut volume = (100. * 6. + 11. * 2. * 25.) * 70.;
    let mut tools = Vec::new();
    for x in [-44.5, 44.5] {
        for y in [-26., 26.] {
            volume -= mount(&mut tools, x, y, 6., 2.25, 4., 3.);
        }
    }
    Stock {
        blank,
        tools,
        volume: volume * 1e-9,
    }
}

fn generate(case: &str, dir: &Path) {
    let Stock {
        blank,
        tools,
        volume,
    } = match case {
        "bracket" => bracket(),
        "housing" => housing(false),
        "vented" => housing(true),
        "adapter" => adapter(),
        "heatsink" => heatsink(),
        "molded" => molded::stock(false),
        "cover" => molded::stock(true),
        "grille" => plates::grille(),
        "vacuum" => plates::vacuum(),
        "clevis" => drivetrain::clevis(),
        "coupling" => drivetrain::coupling(),
        "manifold" => machines::manifold(),
        "impeller" => machines::impeller(),
        "pins" => machines::pins(),
        _ => panic!("unknown fixture"),
    };
    let blank = reload(&blank, dir, "blank.step");
    let tools: Vec<_> = tools
        .into_iter()
        .enumerate()
        .map(|(i, (add, b))| {
            let name = format!("{i:02}-{}.step", if add { "add" } else { "cut" });
            (add, reload(&b, dir, &name))
        })
        .collect();
    let edges: Vec<_> = blank
        .edges()
        .filter(|&e| {
            if case != "bracket" {
                return false;
            }
            let [a, b] = blank.edge_ends(e).unwrap();
            (blank.position(a) - blank.position(b))
                .cross(Vec3::Y)
                .norm()
                < 1e-10
        })
        .collect();
    let lid: Vec<_> = blank
        .faces()
        .filter(|&f| blank.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .collect();
    match case {
        "bracket" => assert_eq!(edges.len(), 6),
        "housing" | "vented" => assert_eq!(lid.len(), 1),
        _ => {}
    }
    let build = || {
        let mut result = match case {
            "bracket" => Some(blend_edges(&blank, &edges, 0.003).unwrap()),
            "housing" | "vented" => Some(hollow(&blank, 0.002, &lid).unwrap()),
            _ => None,
        };
        for (add, tool) in &tools {
            let b = result.as_ref().unwrap_or(&blank);
            result = Some(
                if *add {
                    unite(b, tool)
                } else {
                    subtract(b, tool)
                }
                .unwrap(),
            );
        }
        result.unwrap()
    };
    let result = build();
    let expected = properties(&result);
    assert!(
        (expected[0] - volume).abs() < 1e-11,
        "{} != {volume}",
        expected[0]
    );
    for _ in 0..5 {
        let start = Instant::now();
        let b = black_box(build());
        println!("build {}", start.elapsed().as_nanos());
        verify(&b, expected);
    }
    reload(&result, dir, "result.step");
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let dir = Path::new(&args[2]);
    let mode = args.get(3).map(String::as_str);
    if mode == Some("idle") {
        return;
    }
    if mode.is_none() {
        generate(&args[1], dir);
    }
    let raw = fs::read_to_string(dir.join("result.step")).unwrap();
    let read = || step::read_text(&raw).unwrap();
    let parts = read();
    let [b] = parts.as_slice() else { panic!() };
    let props = properties(b);
    println!("faces {}", b.census().faces);
    if mode == Some("read") {
        return;
    }
    let opts = FacetOptions::new(0.00005, 0.2);
    for i in 0..if mode.is_some() { 1 } else { 6 } {
        if i != 0 {
            let start = Instant::now();
            let copy = black_box(read());
            println!("read {}", start.elapsed().as_nanos());
            assert_eq!(copy.len(), 1);
            verify(&copy[0], props);
        }
        let start = Instant::now();
        let mesh = black_box(tessellate(b, &opts).unwrap());
        let ns = start.elapsed().as_nanos();
        assert!(mesh.is_closed() && (mesh.volume() / props[0] - 1.).abs() < 0.01);
        if i != 0 {
            println!("mesh {ns} {}", mesh.triangles.len());
        }
    }
}
