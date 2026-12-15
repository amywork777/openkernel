//! Exchange a quarter bend at increasing sweep accuracy. Only I/O is timed.
use openkernel_bench::Samples;
use openkernel_geom::{Circle, Curve};
use openkernel_math::Vec3;
use openkernel_model::{mass_properties, sweep_along, SweepOptions};
use openkernel_step as step;
use openkernel_topo::{check, compare};
use openkernel_xt as xt;
use std::f64::consts::PI;

fn main() {
    let path = Curve::Circle(Circle::new(Vec3::ZERO, -Vec3::Y, Vec3::X, 4.).unwrap());
    let section = Curve::Circle(Circle::new(4. * Vec3::X, Vec3::Z, Vec3::Y, 1.).unwrap());
    for tolerance in [1e-4, 1e-6, 1e-8] {
        let body = sweep_along(&section, &path, 0., PI / 2., &SweepOptions { tolerance }).unwrap();
        for format in ["XT", "STEP"] {
            let save = || match format {
                "XT" => xt::write_text(&[&body], &Default::default()).unwrap(),
                _ => step::write_text(&body, step::Schema::Ap214).unwrap(),
            };
            let mut writes = Samples::default();
            let mut reads = Samples::default();
            let reference = save();
            for i in 0..8 {
                let file = if i == 0 {
                    reference.clone()
                } else {
                    writes.time(save)
                };
                assert_eq!(file, reference);
                let load = || match format {
                    "XT" => xt::read_text(&file).unwrap(),
                    _ => step::read_text(&file).unwrap(),
                };
                let parts = if i == 0 { load() } else { reads.time(load) };
                assert_eq!(parts.len(), 1);
                let copy = &parts[0];
                if format == "XT" {
                    compare(&body, copy).unwrap();
                }
                assert_eq!(check(copy), []);
                let c = copy.census();
                assert_eq!((c.faces, c.edges, c.vertices), (3, 2, 0));
                let m = mass_properties(copy).unwrap();
                // Unit disk travels 2π along the bend. Include both end caps.
                assert!((m.volume / (2. * PI * PI) - 1.).abs() < 20. * tolerance);
                assert!((m.area / (4. * PI * PI + 2. * PI) - 1.).abs() < 20. * tolerance);
            }
            println!("{format} bend at {tolerance:e}, {} bytes", reference.len());
            writes.report("write", reference.len() as f64, "bytes");
            reads.report("read", reference.len() as f64, "bytes");
        }
    }
}
