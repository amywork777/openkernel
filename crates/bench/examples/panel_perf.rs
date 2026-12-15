//! Mesh both implementations' common STEP roof, or score OCCT triangles.
use openkernel_bench::panel::{panel, trimmed_panel};
use openkernel_geom::{NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::{tessellate, FacetOptions};
use openkernel_step as step;
use std::{env, fs, hint::black_box, path::Path, time::Instant};

fn score(s: &NurbsSurface, triangles: impl Iterator<Item = [Vec3; 3]>) {
    let (mut gap, mut turn) = (0_f64, 0_f64);
    let mut count = 0;
    for corners in triangles {
        count += 1;
        let normals = corners.map(|p| {
            let (u, v) = s.parameters_of(p);
            s.normal(u, v).unwrap()
        });
        for k in 0..3 {
            let (a, b) = (normals[k], normals[(k + 1) % 3]);
            turn = turn.max(a.cross(b).norm().atan2(a.dot(b)));
        }
        let [a, b, c] = corners;
        for i in 0..=6 {
            for j in 0..=6 - i {
                let p = a + (b - a) * (i as f64 / 6.) + (c - a) * (j as f64 / 6.);
                let (u, v) = s.parameters_of(p);
                let distance = p.distance(s.point(u, v));
                assert!(distance.is_finite());
                gap = gap.max(distance);
            }
        }
    }
    assert!(count > 0);
    println!("error {count} {} {turn}", 1000. * gap);
}

fn main() {
    let args: Vec<_> = env::args().collect();
    let file = Path::new(&args[1]);
    let (layout, size) = args[2].split_once('-').unwrap_or(("full", &args[2]));
    let spans: usize = size.parse().unwrap();
    let chord: f64 = args[3].parse::<f64>().unwrap() / 1000.;
    if args.len() == 4 {
        let body = match layout {
            "full" => panel(spans, true),
            "crop" => trimmed_panel(spans, false),
            "window" => trimmed_panel(spans, true),
            _ => panic!("unknown panel layout"),
        };
        fs::write(file, step::write_text(&body, step::Schema::Ap214).unwrap()).unwrap();
    }
    let parts = step::read_text(&fs::read_to_string(file).unwrap()).unwrap();
    let [b] = parts.as_slice() else { panic!() };
    let (roof, s) = b
        .faces()
        .find_map(|f| match b.surface(b.face(f).surface?).def.as_basic()? {
            Surface::Nurbs(s) => Some((f, s)),
            _ => None,
        })
        .unwrap();
    assert_eq!(s.counts(), (spans + 3, spans + 2));
    if let Some(path) = args.get(4) {
        let text = fs::read_to_string(path).unwrap();
        score(
            s,
            text.lines().map(|line| {
                let mut coords = line.split_whitespace().map(|v| v.parse::<f64>().unwrap());
                let mut next = || coords.next().unwrap() * 1e-3;
                let t = std::array::from_fn(|_| Vec3::new(next(), next(), next()));
                assert!(coords.next().is_none());
                t
            }),
        );
        return;
    }
    let opts = FacetOptions::new(chord, 0.2);
    for i in 0..6 {
        let start = Instant::now();
        let mesh = black_box(tessellate(b, &opts).unwrap());
        let ns = start.elapsed().as_nanos();
        assert!(mesh.is_closed());
        if i > 0 {
            println!("mesh {} {ns}", mesh.triangles.len());
        }
        if i == 5 {
            score(
                s,
                mesh.triangles
                    .iter()
                    .zip(&mesh.faces)
                    .filter(|(_, f)| **f == roof)
                    .map(|(t, _)| t.map(|i| mesh.points[i as usize])),
            );
        }
    }
}
