use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface, Plane};
use openkernel_math::{Interval, Transform, Vec3};
use openkernel_model::*;
#[test]
fn rational_trimmed_arrangements_retain_supports_and_measures_through_exchange() {
    for rational in [false, true] {
        for scale in [0.1, 1., 10.] {
            let d = NurbsDirection {
                degree: 2,
                knots: KnotVector::bezier(2, 0., 1.).unwrap(),
                count: 3,
            };
            let z = [0.4, -0.4, 0.4];
            let points = (0..3)
                .flat_map(|i| {
                    (0..3).map(move |j| {
                        Vec3::new(2. * i as f64 - 2., 2. * j as f64 - 2., z[i] + z[j])
                    })
                })
                .collect();
            let weights = rational.then(|| (0..9).map(|i| 1. + 0.002 * i as f64).collect());
            let s = NurbsSurface::new(d.clone(), d, points, weights).unwrap();
            let uv = Interval::new(0., 1.);
            let skin = surface_sheet(&s.into(), uv, uv).unwrap();
            let tool = surface_sheet(
                &Plane::new(Vec3::Z * 0.2, Vec3::Z, Vec3::X).unwrap().into(),
                Interval::new(-3., 3.),
                Interval::new(-3., 3.),
            )
            .unwrap();
            let pose = Transform::scaling(Vec3::ZERO, scale)
                .unwrap()
                .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.6).unwrap())
                .then(&Transform::translation(Vec3::new(3., -2., 1.)));
            let skin = copy_under(&skin, &pose);
            let tool = copy_under(&tool, &pose);
            let arranged = arrange_sheets(&[&skin, &tool]).unwrap();
            for (body, original) in arranged.iter().zip([&skin, &tool]) {
                assert_eq!(body.faces().count(), 2);
                assert!(
                    (mass_properties(body).unwrap().area - mass_properties(original).unwrap().area)
                        .abs()
                        < 1e-6 * scale * scale
                );
                let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
                let step =
                    openkernel_step::write_text(body, openkernel_step::Schema::Ap242).unwrap();
                let construction: Vec<_> = body
                    .surfaces()
                    .filter(|&id| !body.faces().any(|f| body.face(f).surface == Some(id)))
                    .collect();
                assert!(!construction.is_empty());
                let mut ambiguous = body.clone();
                for &id in &construction {
                    let support = body.surface(id);
                    ambiguous.add_surface(support.def.clone(), support.sense);
                }
                assert!(matches!(
                    openkernel_step::write_text(&ambiguous, openkernel_step::Schema::Ap242),
                    Err(openkernel_step::Error::Unsupported(s)) if s == "ambiguous curve support"
                ));
                let mut missing = body.clone();
                for id in construction {
                    assert!(missing.discard_if_unused(id));
                }
                assert!(matches!(
                    openkernel_step::write_text(&missing, openkernel_step::Schema::Ap242),
                    Err(openkernel_step::Error::Unsupported(s)) if s == "missing curve support"
                ));
                for restored in [
                    openkernel_xt::read_text(&xt).unwrap().remove(0),
                    openkernel_step::read_text(&step).unwrap().remove(0),
                ] {
                    assert!(openkernel_topo::check(&restored).is_empty());
                    let a = restored.census();
                    let b = body.census();
                    assert_eq!(
                        (a.faces, a.loops, a.fins, a.edges, a.vertices),
                        (b.faces, b.loops, b.fins, b.edges, b.vertices)
                    );
                    assert!(
                        (mass_properties(&restored).unwrap().area
                            - mass_properties(body).unwrap().area)
                            .abs()
                            < 1e-6 * scale * scale
                    );
                }
            }
        }
    }
}

#[test]
fn self_crossing_parameter_branches_survive_xt_and_step() {
    let u = NurbsDirection {
        degree: 3,
        knots: KnotVector::bezier(3, 0., 1.).unwrap(),
        count: 4,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let points = [(-1., 0.), (2., 2.), (-2., 2.), (1., 0.)]
        .into_iter()
        .flat_map(|(x, y)| [Vec3::new(x, y, 0.), Vec3::new(x, y, 1.)])
        .collect();
    let s =
        NurbsSurface::new(u, v, points, Some(vec![1., 1., 1.1, 1.1, 1.1, 1.1, 1., 1.])).unwrap();
    let skin = surface_sheet(&s.into(), Interval::new(0., 1.), Interval::new(0., 1.)).unwrap();
    let split = arrange_sheet_self_intersections(&skin).unwrap();
    let expected = mass_properties(&split).unwrap().area;
    let xt = openkernel_xt::write_text(&[&split], &Default::default()).unwrap();
    let step = openkernel_step::write_text(&split, openkernel_step::Schema::Ap242).unwrap();
    let reversed = step
        .lines()
        .map(|line| {
            if line.contains("=TRIMMED_CURVE(") {
                let mut fields: Vec<_> = line.split(',').collect();
                assert_eq!(fields.len(), 6);
                fields.swap(2, 3);
                fields[4] = ".F.";
                fields.join(",")
            } else if line.contains("=EDGE_CURVE(") {
                if line.ends_with(",.T.);") {
                    line.replace(",.T.);", ",.F.);")
                } else {
                    line.replace(",.F.);", ",.T.);")
                }
            } else {
                line.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    let invalid = step.replacen("PARAMETER_VALUE(0.0)", "PARAMETER_VALUE(-10.0)", 1);
    assert_ne!(invalid, step);
    assert!(openkernel_step::read_text(&invalid).is_err());
    for (format, restored) in [
        openkernel_xt::read_text(&xt).unwrap().remove(0),
        openkernel_step::read_text(&step).unwrap().remove(0),
        openkernel_step::read_text(&reversed).unwrap().remove(0),
    ]
    .into_iter()
    .enumerate()
    {
        assert!(openkernel_topo::check(&restored).is_empty());
        assert_eq!(restored.faces().count(), 3);
        assert!(
            (mass_properties(&restored).unwrap().area - expected).abs() < 1e-6,
            "format {format} expected {expected} restored {}",
            mass_properties(&restored).unwrap().area
        );
        assert_eq!(mass_properties(&restored).unwrap().volume, 0.);
    }
}
