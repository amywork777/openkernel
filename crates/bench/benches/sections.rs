//! Compare identical cylinder cuts on analytic and rational supports.
//! A second rational case also varies the section and its centre.
use openkernel_bench::Samples;
use openkernel_geom::{NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, boolean, cylinder, mass_properties, BooleanOp::*};
use openkernel_topo::{check, compare, Body, Sense};
use std::{f64::consts::PI, hint::black_box};

fn blank(spline: bool) -> Body {
    let mut b = cylinder(&Frame::world(), 2., 4.).unwrap();
    if spline {
        let p = Vec3::X * 2.;
        let line = NurbsCurve::segment(p, p + 4. * Vec3::Z).unwrap();
        let net = NurbsSurface::revolve(&line, Vec3::ZERO, Vec3::Z).unwrap();
        let wall = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
        let s = b.add_surface(Surface::Nurbs(net), Sense::Positive);
        b.set_face_surface(wall, Some(s), Sense::Positive);
    }
    b
}

fn run(label: &str, source: Body, integral: fn(f64) -> f64) {
    let xt = openkernel_xt::write_text(&[&source], &Default::default()).unwrap();
    let b = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(&source, &b).unwrap();
    let t = 0.5;
    let tool = block(&Frame::at(Vec3::Z * (4. * t - 20.)), 20., 20., 20.).unwrap();
    let lower = integral(t);
    let upper = integral(1.) - lower;
    let mut solve = Samples::default();
    let mut checker = Samples::default();
    let mut save = Samples::default();
    let mut load = Samples::default();
    let mut step_save = Samples::default();
    let mut step_load = Samples::default();
    let mut sizes = None;
    for n in 0..8 {
        let cut = || {
            [
                (Intersect, lower),
                (Subtract, upper),
                (Unite, 8000. + upper),
            ]
            .map(|(op, volume)| {
                (
                    boolean(black_box(&b), black_box(&tool), op, &Default::default()).unwrap(),
                    volume,
                )
            })
        };
        let results = if n == 0 { cut() } else { solve.time(cut) };
        let parts = [0, 1, 2].map(|k| &results[k].0);
        let validate = || parts.map(check);
        let faults = if n == 0 {
            validate()
        } else {
            checker.time(validate)
        };
        assert!(faults.iter().all(Vec::is_empty));
        let write_xt =
            || openkernel_xt::write_text(black_box(&parts), &Default::default()).unwrap();
        let data = if n == 0 {
            write_xt()
        } else {
            save.time(write_xt)
        };
        let read_xt = || openkernel_xt::read_text(black_box(&data)).unwrap();
        let restored = if n == 0 {
            read_xt()
        } else {
            load.time(read_xt)
        };
        let write_step = || {
            openkernel_step::write_parts(black_box(&parts), openkernel_step::Schema::Ap214).unwrap()
        };
        let file = if n == 0 {
            write_step()
        } else {
            step_save.time(write_step)
        };
        let read_step = || openkernel_step::read_text(black_box(&file)).unwrap();
        let step = if n == 0 {
            read_step()
        } else {
            step_load.time(read_step)
        };
        let bytes = (data.len(), file.len());
        assert_eq!(*sizes.get_or_insert(bytes), bytes);
        assert_eq!(step.len(), 3);
        assert_eq!(restored.len(), 3);
        for (k, (result, expected)) in results.iter().enumerate() {
            compare(result, &restored[k]).unwrap();
            for body in [result, &restored[k], &step[k]] {
                let m = mass_properties(body).unwrap();
                assert!(
                    (m.volume - expected).abs() < 1e-7,
                    "{label} result {k} volume {}",
                    m.volume
                );
            }
        }
    }
    let (a, b) = sizes.unwrap();
    println!("{label} 3 operations, {a} XT bytes, {b} STEP bytes");
    for (name, mut samples) in [
        ("solve", solve),
        ("checker", checker),
        ("XT save", save),
        ("XT load", load),
        ("STEP save", step_save),
        ("STEP load", step_load),
    ] {
        samples.report(name, 3., "results");
    }
}
fn main() {
    for (label, rational) in [("analytic cylinder", false), ("rational cylinder", true)] {
        run(label, blank(rational), |t| 16. * PI * t)
    }
    run(
        "moving ellipse",
        openkernel_corpus::profiles::elliptical_loft(),
        |t| 4. * PI * (2. * t + t * t / 2. + 2. * t.powi(3) / 3. + t.powi(4) / 4.),
    );
}
