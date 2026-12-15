//! In-memory half of the offline, paired exchange benchmark.
use openkernel_corpus::tiled_cube;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, cylinder, mass_properties, subtract, tessellate, Body, FacetOptions,
};
use openkernel_step as step;
use openkernel_xt as xt;
use std::{env, fs, hint::black_box, time::Instant};

fn sample<T>(task: &str, mut work: impl FnMut() -> T, verify: impl Fn(&T)) {
    for i in 0..6 {
        let start = Instant::now();
        let result = black_box(work());
        let ns = start.elapsed().as_nanos();
        verify(&result);
        if i != 0 {
            println!("{task} {ns}");
        }
    }
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let body = if args[1] == "plate" {
        let mut b = block(&Frame::world(), 1., 1., 0.1).unwrap();
        for x in [-0.3, 0., 0.3] {
            for y in [-0.3, 0., 0.3] {
                let tool = cylinder(&Frame::at(Vec3::new(x, y, -0.1)), 0.08, 0.3).unwrap();
                b = subtract(&b, &tool).unwrap();
            }
        }
        b
    } else {
        tiled_cube(args[1].parse().unwrap()).unwrap()
    };
    let m = mass_properties(&body).unwrap();
    let faces = body.census().faces;
    let check = |parts: &Vec<Body>| {
        assert_eq!(parts.len(), 1);
        let b = &parts[0];
        assert_eq!(b.census().faces, faces);
        assert!(openkernel_topo::check(b).is_empty());
        let v = mass_properties(b).unwrap();
        assert!((m.volume - v.volume).abs() < 1e-8 && (m.area - v.area).abs() < 1e-8);
    };
    if let Some(file) = args.get(3) {
        check(&step::read_text(&fs::read_to_string(file).unwrap()).unwrap());
        return;
    }
    let text = step::write_text(&body, step::Schema::Ap214).unwrap();
    fs::write(&args[2], &text).unwrap();
    println!("shape {faces} {} {}", m.volume, m.area);
    let parts = step::read_text(&text).unwrap();
    check(&parts);
    let b = &parts[0];
    let save = || step::write_text(b, step::Schema::Ap214).unwrap();
    let expected = save();
    check(&step::read_text(&expected).unwrap());
    sample("step_read", || step::read_text(&text).unwrap(), check);
    sample("step_write", save, |out| assert_eq!(out, &expected));
    let opts = FacetOptions::new(0.0005, 0.2);
    sample(
        "mesh",
        || tessellate(b, &opts).unwrap(),
        |mesh| {
            assert!(mesh.is_closed() && !mesh.triangles.is_empty());
        },
    );
    let save = || xt::write_text(&[b], &Default::default()).unwrap();
    let xt = save();
    sample("xt_read", || xt::read_text(&xt).unwrap(), check);
    sample("xt_write", save, |out| assert_eq!(out, &xt));
}
