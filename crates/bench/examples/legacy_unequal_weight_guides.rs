//! The exact unequal-weight fixtures of four older refusal tests, exported for
//! an independent station and geometry audit, plus three interior-rail misses.
use openkernel_geom::{KnotVector, NurbsCurve};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
use openkernel_topo::Body;
use std::{fmt::Write, path::Path};

struct Case {
    name: &'static str,
    sections: Vec<NurbsCurve>,
    options: SheetLoftOptions,
    stations_met: bool,
}
fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let degree = points.len() - 1;
    let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
    NurbsCurve::new(degree, knots, points, weights).unwrap()
}
fn reweighted(c: &NurbsCurve, weights: Vec<f64>) -> NurbsCurve {
    NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        c.points().to_vec(),
        Some(weights),
    )
    .unwrap()
    .with_periodic(c.is_periodic())
    .unwrap()
}
fn lighter(c: &NurbsCurve) -> NurbsCurve {
    let mut weights = c.weights().unwrap().to_vec();
    weights[1] *= 0.9;
    reweighted(c, weights)
}
fn corners() -> Vec<Vec3> {
    vec![Vec3::X, Vec3::X + Vec3::Y, Vec3::Y]
}
fn guide(parameter: f64, curve: NurbsCurve) -> SheetGuide {
    SheetGuide { parameter, curve }
}

// sheet_rational_multiple_guides.rs
fn multiple_guides() -> Case {
    let c = bezier(corners(), Some(vec![1., 0.7, 1.]));
    let mut sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|v| c.transformed(&Transform::translation(Vec3::Z * (3. * v))))
        .collect();
    sections[1] = bezier(sections[1].points().to_vec(), Some(vec![1., 0.8, 1.]));
    let guides = [0., 1.]
        .iter()
        .map(|&u| {
            let p = c.point(u);
            guide(u, bezier(vec![p, p + Vec3::Z * 3.], None))
        })
        .collect();
    Case {
        name: "rational_multiple_guides",
        sections,
        options: SheetLoftOptions {
            parameters: Some(vec![0., 0.5, 1.]),
            guides,
            ..Default::default()
        },
        stations_met: true,
    }
}
// sheet_rational_guide_translations.rs
fn guide_translations() -> Case {
    let c = bezier(corners(), Some(vec![1., 0.5_f64.sqrt(), 1.]));
    let m = bezier(
        vec![Vec3::ZERO, Vec3::new(1.5, 0., 1.5), Vec3::Z * 3.],
        Some(vec![1., 0.5_f64.sqrt(), 1.]),
    );
    let mut sections: Vec<_> = [0., 0.37, 1.]
        .iter()
        .map(|&v| c.transformed(&Transform::translation(m.point(v))))
        .collect();
    sections[1] = lighter(&sections[1]);
    let rail = m.transformed(&Transform::translation(c.point(0.)));
    Case {
        name: "rational_guide_translations",
        sections,
        options: SheetLoftOptions {
            parameters: Some(vec![0., 0.37, 1.]),
            guides: vec![guide(0., rail)],
            ..Default::default()
        },
        stations_met: true,
    }
}
// sheet_rational_guide_families.rs
fn family_rail(point: Vec3, path: &NurbsCurve, slope: f64) -> NurbsCurve {
    let p = path.points();
    let w = path.weights().unwrap();
    let end = 1. + slope;
    let weights = [w[0], (w[0] + 2. * w[1]) / 3., (2. * w[1] + w[2]) / 3., w[2]];
    let numerator = [
        p[0] * w[0],
        (p[0] * w[0] + p[1] * (2. * w[1])) / 3.,
        (p[1] * (2. * w[1]) + p[2] * w[2]) / 3.,
        p[2] * w[2],
    ];
    let scale = [
        w[0],
        (w[0] * end + 2. * w[1]) / 3.,
        (2. * w[1] * end + w[2]) / 3.,
        w[2] * end,
    ];
    bezier(
        (0..4)
            .map(|i| (numerator[i] + point * scale[i]) / weights[i])
            .collect(),
        Some(weights.to_vec()),
    )
}
fn guide_families() -> Case {
    let c = bezier(corners(), Some(vec![1., 0.7, 1.]));
    let d = bezier(
        vec![
            Vec3::ZERO,
            Vec3::new(0.25, 0.1, 1.),
            Vec3::new(0.1, 0.3, 3.),
        ],
        Some(vec![1., 0.8, 1.]),
    );
    let mut sections: Vec<_> = [0., 1.]
        .iter()
        .map(|&v| {
            c.transformed(&Transform::scaling(Vec3::ZERO, 1. + 0.2 * v).unwrap())
                .transformed(&Transform::translation(d.point(v)))
        })
        .collect();
    sections[1] = bezier(sections[1].points().to_vec(), Some(vec![1., 0.8, 1.]));
    let guides = [1., 0.]
        .iter()
        .map(|&u| guide(u, family_rail(c.point(u), &d, 0.2)))
        .collect();
    Case {
        name: "rational_guide_families",
        sections,
        options: SheetLoftOptions {
            degree: 3,
            parameters: Some(vec![0., 1.]),
            guides,
        },
        stations_met: true,
    }
}
// sheet_guided_rational_lofts.rs
fn guided_rational() -> Case {
    let mut sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|t| {
            NurbsCurve::conic(Vec3::Z * (3. * t), Vec3::X, Vec3::Y)
                .unwrap()
                .over(0., 1.)
                .unwrap()
        })
        .collect();
    sections[1] = lighter(&sections[1]);
    let (a, b, shift) = (Vec3::X, Vec3::X + Vec3::Z * 3., Vec3::Y);
    let rail = bezier(
        vec![
            a,
            a + (b - a) / 3. + shift / 6.,
            a + (b - a) * (2. / 3.) - shift / 6.,
            b,
        ],
        None,
    )
    .insert_knot(0.29)
    .unwrap()
    .insert_knot(0.71)
    .unwrap();
    Case {
        name: "guided_rational_lofts",
        sections,
        options: SheetLoftOptions {
            parameters: Some(vec![0., 0.5, 1.]),
            guides: vec![guide(0., rail)],
            ..Default::default()
        },
        stations_met: true,
    }
}
// The three periodic multiple-guide tests, whose rails sit at u=.125 and .625.
fn interior(name: &'static str, flare: f64, path: Option<Vec<f64>>) -> Case {
    let ring = NurbsCurve::conic(Vec3::ZERO, Vec3::X, Vec3::Y)
        .unwrap()
        .over(0., 1.)
        .unwrap();
    let offsets = [
        Vec3::ZERO,
        Vec3::new(0.4 / 3., -0.3 / 6., 1.),
        Vec3::new(0.4 / 3., 0.3 / 6., 2.),
        Vec3::Z * 3.,
    ];
    let q = bezier(offsets.to_vec(), path.clone());
    let mut sections: Vec<_> = [0., 0.5, 1.]
        .iter()
        .map(|&v| {
            ring.transformed(&Transform::scaling(Vec3::ZERO, 1. + flare * v).unwrap())
                .transformed(&Transform::translation(q.point(v)))
        })
        .collect();
    sections[1] = lighter(&sections[1]);
    let guides = [0.125, 0.625]
        .iter()
        .map(|&u| {
            let p = ring.point(u);
            let points = offsets
                .iter()
                .enumerate()
                .map(|(i, o)| p * (1. + flare * i as f64 / 3.) + *o)
                .collect();
            guide(u, bezier(points, path.clone()))
        })
        .collect();
    Case {
        name,
        sections,
        options: SheetLoftOptions {
            degree: 2,
            parameters: Some(vec![0., 0.5, 1.]),
            guides,
        },
        stations_met: false,
    }
}
fn json(c: &NurbsCurve) -> String {
    let points: Vec<_> = c.points().iter().map(|p| [p.x, p.y, p.z]).collect();
    let weights = c
        .weights()
        .map_or_else(|| vec![1.; points.len()], <[f64]>::to_vec);
    format!(
        "{{\"degree\":{},\"periodic\":{},\"knots\":{:?},\"points\":{points:?},\"weights\":{weights:?}}}",
        c.degree(),
        c.is_periodic(),
        c.knots().as_slice()
    )
}
fn export(body: &Body, periodic: bool, out: &Path, stem: &str) {
    let topology = |b: &Body| {
        assert!(openkernel_topo::check(b).is_empty());
        assert_eq!(b.faces().count(), 1);
        assert_eq!(b.edges().count(), if periodic { 2 } else { 4 });
        assert_eq!(b.vertices().count(), if periodic { 0 } else { 4 });
    };
    topology(body);
    let area = mass_properties(body).unwrap().area;
    let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    std::fs::write(out.join(format!("{stem}.x_t")), &xt).unwrap();
    for (label, schema) in [
        ("Ap214", openkernel_step::Schema::Ap214),
        ("Ap242", openkernel_step::Schema::Ap242),
    ] {
        let step = openkernel_step::write_text(body, schema).unwrap();
        std::fs::write(out.join(format!("{stem}-{label}.step")), &step).unwrap();
        for bodies in [
            openkernel_step::read_text(&step).unwrap(),
            openkernel_xt::read_text(&xt).unwrap(),
        ] {
            assert_eq!(bodies.len(), 1);
            topology(&bodies[0]);
            assert!((mass_properties(&bodies[0]).unwrap().area / area - 1.).abs() < 1e-7);
        }
    }
}
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let path = Some(vec![1., 0.8, 1.2, 1.]);
    let mut rows = Vec::new();
    for case in [
        multiple_guides(),
        guide_translations(),
        guide_families(),
        guided_rational(),
        interior("interior_periodic_multiple_guides", 0., None),
        interior("interior_periodic_rational_multiple_guides", 0., path),
        interior("interior_flared_periodic_multiple_guides", -0.2, None),
    ] {
        let sections: Vec<_> = case.sections.iter().map(json).collect();
        let guides: Vec<_> = case
            .options
            .guides
            .iter()
            .map(|g| {
                format!(
                    "{{\"parameter\":{:?},\"curve\":{}}}",
                    g.parameter,
                    json(&g.curve)
                )
            })
            .collect();
        let mut row = format!(
            "{{\"name\":{:?},\"stations_met\":{},\"degree\":{},\"stations\":{:?},\"sections\":[{}],\"guides\":[{}]",
            case.name,
            case.stations_met,
            case.options.degree,
            case.options.parameters.as_ref().unwrap(),
            sections.join(","),
            guides.join(",")
        );
        match loft_sheet(&case.sections, &case.options) {
            Ok(body) => {
                let periodic = case.sections[0].is_periodic();
                export(&body, periodic, &out, case.name);
                let area = mass_properties(&body).unwrap().area;
                write!(row, ",\"accepted\":true,\"native_area\":{area:?}").unwrap();
            }
            Err(e) => write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string()).unwrap(),
        }
        row.push('}');
        rows.push(row);
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
    println!("Generated {} older unequal-weight fixtures", rows.len());
}
