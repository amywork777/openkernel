//! Frozen spline-refined polynomial and homogeneous filling jets.
#[path = "support/refined_fill_protocol.rs"]
mod protocol;
use openkernel_geom::{NurbsCurve, NurbsSurface, Surface};
use openkernel_model::{mass_properties, RationalSheetJet, SheetJet};
use std::{fmt::Write, path::PathBuf};
fn support(b: &openkernel_topo::Body) -> &NurbsSurface {
    let f = b.faces().next().unwrap();
    let Surface::Nurbs(s) = b
        .surface(b.face(f).surface.unwrap())
        .def
        .as_basic()
        .unwrap()
    else {
        panic!("spline")
    };
    s
}
fn curves(j: &SheetJet) -> Vec<&NurbsCurve> {
    [&j.position, &j.tangent]
        .into_iter()
        .chain(j.curvature.iter())
        .collect()
}
fn inputs(jets: &[RationalSheetJet]) -> String {
    let curve = |c: &NurbsCurve| {
        format!(
            "{{\"degree\":{},\"knots\":{:?},\"points\":{:?},\"domain\":[{},{}]}}",
            c.degree(),
            c.knots().as_slice(),
            c.points()
                .iter()
                .map(|p| [p.x, p.y, p.z])
                .collect::<Vec<_>>(),
            c.domain().low,
            c.domain().high
        )
    };
    format!(
        "[{}]",
        jets.iter()
            .map(|j| format!(
                "{{\"numerator\":[{}],\"weight\":[{}]}}",
                curves(&j.numerator)
                    .into_iter()
                    .map(curve)
                    .collect::<Vec<_>>()
                    .join(","),
                curves(&j.weight)
                    .into_iter()
                    .map(curve)
                    .collect::<Vec<_>>()
                    .join(",")
            ))
            .collect::<Vec<_>>()
            .join(",")
    )
}
fn main() {
    let out = PathBuf::from(std::env::args().nth(1).expect("output"));
    let baseline = std::env::args().any(|a| a == "--record-baseline");
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for scale in [0.01, 1.] {
        for rational in [false, true] {
            for order in [1, 2] {
                for (kind, polygon) in protocol::polygons().into_iter().enumerate() {
                    let key = format!("{scale}-{rational}-{order}-{kind}");
                    let jets = protocol::jets(&polygon, scale, rational, order);
                    let input = inputs(&jets);
                    let mut row=format!("{{\"key\":{key:?},\"scale\":{scale},\"rational\":{rational},\"order\":{order},\"kind\":{kind},\"polygon\":{polygon:?},\"inputs\":{input}");
                    match protocol::construct(&polygon, &jets, rational) {
                        Err(e) => {
                            assert!(baseline, "{key}: {e}");
                            write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string())
                                .unwrap();
                        }
                        Ok(b) => {
                            let area = mass_properties(&b).unwrap().area;
                            let mut errors = [0_f64; 6];
                            let mut native_areas = Vec::new();
                            let mut samples: Vec<_> = (0..=64)
                                .flat_map(|i| {
                                    (0..=64).map(move |j| [i as f64 / 64., j as f64 / 64.])
                                })
                                .collect();
                            for (edge, j) in jets.iter().enumerate() {
                                let a = polygon[edge];
                                let b = polygon[(edge + 1) % polygon.len()];
                                let mut ts: Vec<_> = (0..=128).map(|i| i as f64 / 128.).collect();
                                for c in curves(&j.numerator).into_iter().chain(curves(&j.weight)) {
                                    let domain = c.domain();
                                    for &k in c.knots().as_slice() {
                                        let t = (k - domain.low) / domain.length();
                                        if t > 0. && t < 1. {
                                            ts.extend([t - 1e-8, t, t + 1e-8]);
                                        }
                                    }
                                }
                                samples.extend(
                                    ts.into_iter().map(|t| {
                                        [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t]
                                    }),
                                );
                            }
                            let mut check = |b: &openkernel_topo::Body| {
                                assert!(openkernel_topo::check(b).is_empty());
                                assert_eq!(b.kind(), openkernel_topo::BodyKind::Sheet);
                                assert_eq!(b.faces().count(), 1);
                                assert_eq!(b.edges().count(), polygon.len());
                                assert_eq!(b.vertices().count(), polygon.len());
                                let read_area = mass_properties(b).unwrap().area;
                                assert!((read_area / area - 1.).abs() < 1e-7);
                                native_areas.push(read_area);
                                let s = support(b);
                                assert_eq!(s.is_periodic(), (false, false));
                                for &[u, v] in &samples {
                                    let a = s.derivs2(u, v);
                                    let want = protocol::expected(u, v, scale, rational);
                                    for (i, p) in
                                        [a.first.point, a.first.du, a.first.dv, a.duu, a.duv, a.dvv]
                                            .iter()
                                            .enumerate()
                                    {
                                        assert!(p.is_finite() && want[i].is_finite());
                                        errors[i] = errors[i].max(p.distance(want[i]));
                                    }
                                }
                            };
                            check(&b);
                            let step =
                                openkernel_step::write_text(&b, openkernel_step::Schema::Ap214)
                                    .unwrap();
                            let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
                            std::fs::write(out.join(format!("{key}.step")), &step).unwrap();
                            std::fs::write(out.join(format!("{key}.x_t")), &xt).unwrap();
                            for bodies in [
                                openkernel_step::read_text(&step).unwrap(),
                                openkernel_xt::read_text(&xt).unwrap(),
                            ] {
                                assert_eq!(bodies.len(), 1);
                                check(&bodies[0]);
                            }
                            assert!(errors[0] < 1e-6, "{key}: {errors:?}");
                            assert!(
                                errors[1..].iter().all(|e| e / scale < 1e-7),
                                "{key}: {errors:?}"
                            );
                            write!(row,",\"accepted\":true,\"native_area\":{area},\"native_areas\":{native_areas:?},\"native_jet_errors\":{errors:?}").unwrap();
                        }
                    }
                    assert_eq!(input, inputs(&jets));
                    row.push('}');
                    rows.push(row);
                }
            }
        }
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(","))).unwrap();
    println!("Completed {} refined-jet fills", rows.len());
}
