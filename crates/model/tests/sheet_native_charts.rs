use openkernel_geom::{KnotVector, NurbsDirection, NurbsSurface};
use openkernel_math::{Interval, Vec3};
use openkernel_model::{mass_properties, surface_sheet, tessellate, FacetOptions};

#[test]
fn native_isocurves_keep_their_branch_at_regular_tangential_contacts() {
    let points = [
        (-0.5, 0.25),
        (0.75, -0.75),
        (0., 19. / 12.),
        (-0.75, -0.75),
        (0.5, 0.25),
    ];
    let surface = NurbsSurface::new(
        NurbsDirection {
            degree: 4,
            knots: KnotVector::bezier(4, 0., 1.).unwrap(),
            count: 5,
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        },
        points
            .into_iter()
            .flat_map(|(x, y)| [Vec3::new(x, y, 0.), Vec3::new(x, y, 1.)])
            .collect(),
        None,
    )
    .unwrap();
    let (profile, _, _) = surface.translation_profile(1e-12).unwrap();
    // Independent dimension-reduced reference: the area of a unit-height
    // perpendicular translation is the length of its profile, counted once
    // for every parameter branch even when branches touch in space.
    let panels = 16384;
    let length = (0..=panels)
        .map(|i| {
            let weight = if i == 0 || i == panels {
                1.
            } else if i % 2 == 0 {
                2.
            } else {
                4.
            };
            profile.derivative(i as f64 / panels as f64).norm() * weight
        })
        .sum::<f64>()
        / (3. * panels as f64);
    let body = surface_sheet(
        &surface.into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    assert!(openkernel_topo::check(&body).is_empty());
    assert!((mass_properties(&body).unwrap().area - length).abs() < 1e-8);
    let mesh = tessellate(&body, &FacetOptions::new(0.005, 0.15)).unwrap();
    assert!(!mesh.triangles.is_empty() && mesh.triangles.len() < 20000);
    let edge=body.edges().find(|&e|matches!(body.edge_curve(e),Some((openkernel_geom::Curve::Nurbs(c),_)) if c.degree()==4)).unwrap();
    let (openkernel_geom::Curve::Nurbs(c), sense) = body.edge_curve(edge).unwrap() else {
        unreachable!()
    };
    let mut points = c.points().to_vec();
    points[2].y += 0.03;
    let damaged = openkernel_geom::NurbsCurve::new(
        c.degree(),
        c.knots().clone(),
        points,
        c.weights().map(<[f64]>::to_vec),
    )
    .unwrap();
    let mut bad = body.clone();
    let curve = bad.add_curve(damaged, sense);
    bad.set_edge_curve(edge, Some(curve));
    assert!(openkernel_topo::check(&bad)
        .iter()
        .any(|f| f.code == openkernel_topo::FaultCode::EdgeOffSurface));
}

#[test]
fn rational_native_charts_survive_body_transforms() {
    use openkernel_math::Transform;
    let weights = [1.2, 1., 14. / 15., 1., 1.2];
    let poles = [
        (-0.5, 0.25),
        (0.75, -0.75),
        (0., 19. / 12.),
        (-0.75, -0.75),
        (0.5, 0.25),
    ];
    let surface = NurbsSurface::new(
        NurbsDirection {
            degree: 4,
            knots: KnotVector::bezier(4, 0., 1.).unwrap(),
            count: 5,
        },
        NurbsDirection {
            degree: 1,
            knots: KnotVector::bezier(1, 0., 1.).unwrap(),
            count: 2,
        },
        poles
            .into_iter()
            .zip(weights)
            .flat_map(|((x, y), w)| [Vec3::new(x / w, y / w, 0.), Vec3::new(x / w, y / w, 1.)])
            .collect(),
        Some(weights.into_iter().flat_map(|w| [w, w]).collect()),
    )
    .unwrap();
    let body = openkernel_model::surface_sheet(
        &surface.into(),
        Interval::new(0., 1.),
        Interval::new(0., 1.),
    )
    .unwrap();
    let area = openkernel_model::mass_properties(&body).unwrap().area;
    for scale in [0.1, 1., 10.] {
        let pose = Transform::scaling(Vec3::ZERO, scale)
            .unwrap()
            .then(&Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.4).unwrap())
            .then(&Transform::translation(Vec3::new(3., -2., 1.)));
        let moved = openkernel_model::copy_under(&body, &pose);
        let faults = openkernel_topo::check(&moved);

        assert!(faults.is_empty(), "{faults:?}");
        assert!(
            (openkernel_model::mass_properties(&moved).unwrap().area - area * scale * scale).abs()
                < 1e-7 * scale * scale
        );
    }
}
