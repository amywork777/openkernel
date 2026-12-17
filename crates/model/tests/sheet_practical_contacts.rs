use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::Vec3;
use openkernel_model::*;

fn support(b: &Body) -> &NurbsSurface {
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

fn curved_support() -> NurbsSurface {
    let p = [0., 0., 1.];
    let b = [0., 0.5, 0.];
    let dir = openkernel_geom::NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    NurbsSurface::new(
        dir.clone(),
        dir,
        (0..3)
            .flat_map(|i| {
                (0..3).map(move |j| {
                    Vec3::new(
                        i as f64 / 2.,
                        j as f64 / 2.,
                        0.2 * p[i] + 0.3 * p[j] + 0.1 * b[i] * b[j],
                    )
                })
            })
            .collect(),
        None,
    )
    .unwrap()
}

fn edge_near(body: &Body, point: Vec3) -> openkernel_topo::EdgeId {
    body.edges()
        .min_by(|&a, &b| {
            let distance = |e| {
                let (c, _) = body.edge_curve(e).unwrap();
                let r = body.edge_interval(e).unwrap();
                c.point(r.at(0.5)).distance(point)
            };
            distance(a).total_cmp(&distance(b))
        })
        .unwrap()
}

#[test]
fn fills_take_tangent_planes_from_neighbor_faces_and_sew_back() {
    use openkernel_math::Interval;
    let s = curved_support();
    let boxes = [
        ([0.25, 0.75], [0., 0.25]),
        ([0.75, 1.], [0.25, 0.75]),
        ([0.25, 0.75], [0.75, 1.]),
        ([0., 0.25], [0.25, 0.75]),
    ];
    let sheets: Vec<_> = boxes
        .into_iter()
        .map(|(u, v)| {
            surface_sheet(
                &s.clone().into(),
                Interval::new(u[0], u[1]),
                Interval::new(v[0], v[1]),
            )
            .unwrap()
        })
        .collect();
    let mids = [(0.5, 0.25), (0.75, 0.5), (0.5, 0.75), (0.25, 0.5)];
    let sides: Vec<_> = sheets
        .iter()
        .zip(mids)
        .map(|(b, (u, v))| (b, edge_near(b, s.point(u, v))))
        .collect();
    let polygon = [[0., 0.], [1., 0.], [1., 1.], [0., 1.]];
    let fill = fill_sheet_edges(&sides, &polygon, 3).unwrap();
    assert!(openkernel_topo::check(&fill).is_empty());
    for k in 0..=41 {
        let t = k as f64 / 41.;
        for (a, b, c, d) in [
            (t, 0., 0.25 + 0.5 * t, 0.25),
            (1., t, 0.75, 0.25 + 0.5 * t),
            (t, 1., 0.25 + 0.5 * t, 0.75),
            (0., t, 0.25, 0.25 + 0.5 * t),
        ] {
            assert!(support(&fill).point(a, b).distance(s.point(c, d)) < 1e-8);
            assert!(
                support(&fill)
                    .normal(a, b)
                    .unwrap()
                    .cross(s.normal(c, d).unwrap())
                    .norm()
                    < 1e-6
            );
        }
    }
    let mut all: Vec<_> = sheets.iter().collect();
    all.push(&fill);
    let sewn = sew_sheets(&all).unwrap();
    assert_eq!(
        sewn.edges()
            .filter(|&e| sewn.edge(e).fins.len() == 2)
            .count(),
        4
    );
    assert!(!tessellate(&sewn, &FacetOptions::new(0.005, 0.15))
        .unwrap()
        .triangles
        .is_empty());
    let mut reversed = sheets[0].clone();
    reversed.reverse_orientation();
    let mut bad = sides.clone();
    bad[0] = (&reversed, sides[0].1);
    assert!(fill_sheet_edges(&bad, &polygon, 3).is_err());
}

#[test]
fn adjacent_face_fill_accepts_a_five_sided_hole() {
    use openkernel_math::Interval;
    let polygon: Vec<_> = (0..5)
        .map(|i| {
            let t = std::f64::consts::TAU * i as f64 / 5.;
            [0.5 + 0.3 * t.cos(), 0.5 + 0.3 * t.sin()]
        })
        .collect();
    let base = surface_sheet(
        &openkernel_geom::Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X)
            .unwrap()
            .into(),
        Interval::new(-1., 2.),
        Interval::new(-1., 2.),
    )
    .unwrap();
    let mut sheets = Vec::new();
    let mut targets = Vec::new();
    for i in 0..5 {
        let a = Vec3::new(polygon[i][0], polygon[i][1], 0.);
        let b = Vec3::new(polygon[(i + 1) % 5][0], polygon[(i + 1) % 5][1], 0.);
        let out = (b - a).cross(Vec3::Z).normalized().unwrap() * 0.2;
        let p = [a + out, b + out, b, a];
        let wire = (0..4)
            .map(|j| NurbsCurve::segment(p[j], p[(j + 1) % 4]).unwrap())
            .collect();
        sheets.push(trim_sheet_wires(&base, &[wire]).unwrap());
        targets.push((a + b) * 0.5);
    }
    let sides: Vec<_> = sheets
        .iter()
        .zip(targets)
        .map(|(b, p)| (b, edge_near(b, p)))
        .collect();
    let fill = fill_sheet_edges(&sides, &polygon, 4).unwrap();
    let expected = 5. * 0.3 * 0.3 * (std::f64::consts::TAU / 5.).sin() / 2.;
    assert!((mass_properties(&fill).unwrap().area - expected).abs() < 1e-8);
    assert!(openkernel_topo::check(&fill).is_empty());
}

#[test]
fn g2_face_bridges_use_analytic_sphere_curvature() {
    use openkernel_math::{Frame, Interval};
    let solid = sphere(&Frame::world(), 4.).unwrap();
    let face = solid.faces().next().unwrap();
    let source = extract_sheet(&solid, &[face]).unwrap();
    let a = trim_sheet(&source, Interval::new(0.2, 1.2), Interval::new(-0.2, 0.1)).unwrap();
    let b = trim_sheet(&source, Interval::new(0.2, 1.2), Interval::new(0.4, 0.7)).unwrap();
    let ss = source
        .surface(source.face(face).surface.unwrap())
        .def
        .as_basic()
        .unwrap();
    let ea = edge_near(&a, ss.point(0.7, 0.1));
    let eb = edge_near(&b, ss.point(0.7, 0.4));
    let bridge = blend_sheet_edges(&a, ea, &b, eb, 1.2, 2).unwrap();
    let s = support(&bridge);
    for i in 0..=19 {
        for v in [0., 1.] {
            let d = s.derivs2(i as f64 / 19., v);
            let normal = d.first.point.normalized().unwrap();
            assert!(s.normal(i as f64 / 19., v).unwrap().cross(normal).norm() < 1e-6);
            assert!((d.dvv.dot(normal) / d.first.dv.norm_squared() + 0.25).abs() < 1e-6);
        }
    }
}
