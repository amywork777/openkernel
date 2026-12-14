//! One counterbore in a connected plate with an increasing number of holes.
use openkernel_bench::Samples;
use openkernel_corpus::mesh::measure_closed;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, cylinder, mass_properties, subtract, tessellate, FacetOptions};
use openkernel_topo::{check, compare};
use std::{f64::consts::PI, hint::black_box};

fn run(n: usize) {
    let side = 2. * n as f64;
    let mut blank = block(&Frame::world(), side, side, 2.).unwrap();
    for i in 0..n * n {
        let x = 1. + 2. * ((i % n) as f64) - side / 2.;
        let y = 1. + 2. * ((i / n) as f64) - side / 2.;
        let bore = cylinder(&Frame::at(Vec3::new(x, y, -1.)), 0.5, 4.).unwrap();
        blank = subtract(&blank, &bore).unwrap();
    }
    // Odd grids keep the final tool at exactly the same location.
    let tool = cylinder(&Frame::at(Vec3::Z * 1.5), 0.75, 2.).unwrap();
    let holes = (n * n) as f64;
    let v = 2. * side * side - PI * (0.5 * holes + 0.15625);
    let a = 2. * side * side + 8. * side + PI * (1.5 * holes + 0.25);
    let [mut solve, mut save, mut load, mut facet] = std::array::from_fn(|_| Samples::default());
    let mut counts = None;
    for sample in 0..8 {
        let cut = || subtract(black_box(&blank), black_box(&tool)).unwrap();
        let b = if sample == 0 { cut() } else { solve.time(cut) };
        assert!(check(&b).is_empty());
        assert_eq!(b.census().faces, n * n + 8);
        let write = || openkernel_xt::write_text(&[black_box(&b)], &Default::default()).unwrap();
        let text = if sample == 0 {
            write()
        } else {
            save.time(write)
        };
        let read = || {
            openkernel_xt::read_text(black_box(&text))
                .unwrap()
                .remove(0)
        };
        let copy = if sample == 0 { read() } else { load.time(read) };
        compare(&b, &copy).unwrap();
        let mass = mass_properties(&copy).unwrap();
        assert!((mass.volume - v).abs() < 1e-7 && (mass.area - a).abs() < 1e-7);
        let mesh = || tessellate(black_box(&copy), &FacetOptions::new(0.002, 0.12)).unwrap();
        let m = if sample == 0 {
            mesh()
        } else {
            facet.time(mesh)
        };
        let triangles: Vec<_> = m.triangles.iter().map(|t| t.map(|k| k as usize)).collect();
        let stats = measure_closed(&m.points, &triangles).unwrap();
        assert_eq!(stats.euler, 2 - 2 * (n * n) as i64);
        assert!((stats.signed_volume / v - 1.).abs() < 0.005);
        let size = (text.len(), triangles.len());
        assert_eq!(*counts.get_or_insert(size), size);
    }
    let (bytes, triangles) = counts.unwrap();
    println!("{holes} through holes, {bytes} XT bytes, {triangles} triangles");
    solve.report("one counterbore", 1., "cuts");
    save.report("XT save", bytes as f64 / 1e6, "MB");
    load.report("XT load", bytes as f64 / 1e6, "MB");
    facet.report("tessellate", triangles as f64, "triangles");
}
fn main() {
    for n in [1, 3, 5, 9] {
        run(n);
    }
}
