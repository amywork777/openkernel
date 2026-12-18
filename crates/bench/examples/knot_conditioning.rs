//! Frozen published-main diagnosis of knot union and normalized parameter roundoff.
use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::ruled_sheet;
use std::{fmt::Write, path::PathBuf};
fn xyz(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}
fn curve_json(c: &NurbsCurve) -> String {
    format!(
        "{{\"degree\":{},\"knots\":{:?},\"points\":{:?},\"weights\":{:?}}}",
        c.degree(),
        c.knots().as_slice(),
        c.points().iter().map(|p| xyz(*p)).collect::<Vec<_>>(),
        c.weights()
            .map_or_else(|| vec![1.; c.points().len()], |w| w.to_vec())
    )
}
fn support(body: &openkernel_topo::Body) -> &NurbsSurface {
    let f = body.faces().next().unwrap();
    let Surface::Nurbs(s) = body
        .surface(body.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output"));
    std::fs::create_dir_all(&out).unwrap();
    let mut reports = Vec::new();
    for rational in [false, true] {
        let base = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y],
            rational.then(|| vec![1., 0.5_f64.sqrt(), 1.]),
        )
        .unwrap();
        let inserted = base.insert_knot(0.19).unwrap();
        let a = inserted.over(0., 3.).unwrap().over(0., 1.).unwrap();
        let b = inserted.over(6., 9.).unwrap().over(0., 1.).unwrap();
        let ka = a.knots().as_slice()[3];
        let kb = b.knots().as_slice()[3];
        let aa = a.insert_knot(kb).unwrap();
        let bb = b.insert_knot(ka).unwrap();
        let body = ruled_sheet(
            &a,
            &b.transformed(&openkernel_math::Transform::translation(Vec3::Z * 3.)),
        )
        .unwrap();
        let key = if rational { "rational" } else { "polynomial" };
        let step = openkernel_step::write_text(&body, openkernel_step::Schema::Ap214).unwrap();
        std::fs::write(out.join(format!("{key}.step")), step).unwrap();
        let xt = openkernel_xt::write_text(&[&body], &Default::default())
            .map(|s| std::fs::write(out.join(format!("{key}.x_t")), s).unwrap());
        let xt_status = format!("{xt:?}");
        let mut samples: Vec<f64> = (0..=1024).map(|i| i as f64 / 1024.).collect();
        for k in [0.19, ka, kb] {
            for offset in -128_i64..=128 {
                samples.push(f64::from_bits((k.to_bits() as i64 + offset) as u64));
            }
            for d in [1e-12, 1e-10, 1e-8, 1e-6] {
                samples.extend([k - d, k + d]);
            }
        }
        samples.sort_by(f64::total_cmp);
        samples.dedup();
        let mut stages = Vec::new();
        for (name, c) in [
            ("base", base.clone()),
            ("inserted", inserted),
            ("reparam_a", a),
            ("reparam_b", b),
            ("union_a", aa),
            ("union_b", bb),
            ("ruled_iso", support(&body).iso_curve(true, 0.).unwrap()),
        ] {
            let mut observations = String::new();
            for &u in &samples {
                let d = c.derivs(u);
                let e = base.derivs(u);
                if !observations.is_empty() {
                    observations.push(',');
                }
                write!(
                    observations,
                    "{{\"u\":{u:?},\"jet\":{:?},\"error\":{:?}}}",
                    [xyz(d.point), xyz(d.d1), xyz(d.d2)],
                    [
                        d.point.distance(e.point),
                        d.d1.distance(e.d1),
                        d.d2.distance(e.d2)
                    ]
                )
                .unwrap();
            }
            stages.push(format!(
                "{{\"stage\":{name:?},\"curve\":{},\"observations\":[{observations}]}}",
                curve_json(&c)
            ));
        }
        reports.push(format!(
            "{{\"key\":{key:?},\"knots\":[{ka:?},{kb:?}],\"xt\":{xt_status:?},\"stages\":[{}]}}",
            stages.join(",")
        ));
    }
    std::fs::write(
        out.join("native.json"),
        format!("[{}]\n", reports.join(",")),
    )
    .unwrap();
}
