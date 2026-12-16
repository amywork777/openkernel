//! Crossing the exchange boundary must retain the analytic blend surfaces.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, blend_variable, blend_vertex, block, hollow, mass_properties};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare, Body};

fn round_trip(body: &Body, entity: &str) {
    let input = mass_properties(body).unwrap();
    let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(body, &copy).unwrap();
    for schema in [Schema::Ap214, Schema::Ap242] {
        let step = write_text(&copy, schema).unwrap();
        assert!(step.contains(entity));
        // Secondary UV traces may be splines; analytic blend supports must
        // remain analytic through both exchange generations.
        assert_eq!(
            step.contains("B_SPLINE_SURFACE"),
            entity.starts_with("B_SPLINE")
        );
        let back = read_text(&step).unwrap().remove(0);
        assert_eq!(check(&back), []);
        assert_eq!(body.census().faces, back.census().faces);
        let output = mass_properties(&back).unwrap();
        assert!((input.volume - output.volume).abs() < 1e-12);
        assert!((input.area - output.area).abs() < 1e-11);
        assert!(input.centre.distance(output.centre) < 1e-10);
    }
}

#[test]
fn analytic_blends_through_xt_and_step() {
    let b = block(&Frame::world(), 0.04, 0.03, 0.02).unwrap();
    let edge = b
        .edges()
        .find(|&e| {
            let [a, c] = b.edge_ends(e).unwrap().map(|v| b.position(v));
            (a.z - c.z).abs() > 0.019
        })
        .unwrap();
    let v = b.edge_ends(edge).unwrap()[0];
    for radii in [[0.003, 0.006], [0.006, 0.003]] {
        let rolling = blend_variable(&b, edge, radii).unwrap();
        round_trip(&rolling, "CONICAL_SURFACE(");
    }
    let vertex = blend_vertex(&b, v, edge, [0.006, 0.002]).unwrap();
    round_trip(&vertex, "TOROIDAL_SURFACE(");
    let rounded = blend_edges(&b, &b.edges().collect::<Vec<_>>(), 0.004).unwrap();
    let top = rounded
        .faces()
        .find(|&f| {
            matches!(
                rounded
                    .surface(rounded.face(f).surface.unwrap())
                    .def
                    .as_basic(),
                Some(openkernel_geom::Surface::Plane(_))
            ) && rounded.face_normal(f, 0., 0.) == Some(Vec3::Z)
        })
        .unwrap();
    round_trip(
        &hollow(&rounded, 0.001, &[top]).unwrap(),
        "SPHERICAL_SURFACE(",
    );
}

#[test]
fn curved_and_setback_blends_through_xt_and_step() {
    use openkernel_model::{blend_corner, revolve_through, Profile};
    let b = block(&Frame::world(), 0.04, 0.03, 0.02).unwrap();
    let v = b.vertices().next().unwrap();
    let edges = b.edges_at(v);
    let corner = blend_corner(
        &b,
        v,
        [(edges[0], 0.003), (edges[1], 0.005), (edges[2], 0.004)],
    )
    .unwrap();
    round_trip(&corner, "B_SPLINE_SURFACE_WITH_KNOTS");
    let profile = Profile::polygon(
        -Vec3::Y,
        &[
            Vec3::ZERO,
            Vec3::X * 0.03,
            Vec3::new(0.03, 0., 0.02),
            Vec3::Z * 0.02,
        ],
    )
    .unwrap();
    let quarter =
        revolve_through(&profile, Vec3::ZERO, Vec3::Z, std::f64::consts::FRAC_PI_2).unwrap();
    let arc=quarter.edges().find(|&e|matches!(quarter.edge_curve(e),Some((openkernel_geom::Curve::Circle(c),_)) if c.centre.z>0.01)).unwrap();
    round_trip(
        &blend_variable(&quarter, arc, [0.002, 0.006]).unwrap(),
        "B_SPLINE_SURFACE_WITH_KNOTS",
    );
}

#[test]
fn fitted_mixed_corner_and_oblique_rim_through_xt_and_step() {
    use openkernel_model::{blend_corner, cylinder, intersect, subtract};
    let blank = block(&Frame::world(), 0.04, 0.04, 0.03).unwrap();
    let quadrant = block(&Frame::at(Vec3::new(0.02, 0.02, -0.01)), 0.04, 0.04, 0.08).unwrap();
    let ell = subtract(&blank, &quadrant).unwrap();
    let v = ell
        .vertices()
        .find(|&v| ell.position(v).norm() < 1e-8)
        .unwrap();
    let e = ell.edges_at(v);
    let corner = blend_corner(&ell, v, [(e[0], 0.002), (e[1], 0.003), (e[2], 0.004)]).unwrap();
    round_trip(&corner, "B_SPLINE_SURFACE_WITH_KNOTS");
    let axis = Vec3::new(0.4, 0.1, 1.).normalized().unwrap();
    let below = block(
        &Frame::from_z(Vec3::Z * 0.04 - axis * 0.1, axis).unwrap(),
        0.2,
        0.2,
        0.1,
    )
    .unwrap();
    let stock = cylinder(&Frame::world(), 0.03, 0.06).unwrap();
    let sector = intersect(&intersect(&stock, &quadrant).unwrap(), &below).unwrap();
    let edge = sector
        .edges()
        .find(|&e| {
            matches!(
                sector.edge_curve(e),
                Some((openkernel_geom::Curve::Ellipse(_), _))
            )
        })
        .unwrap();
    round_trip(
        &blend_variable(&sector, edge, [0.0016, 0.0042]).unwrap(),
        "B_SPLINE_SURFACE_WITH_KNOTS",
    );
}

#[test]
fn oblique_three_radius_corner_through_xt_and_step() {
    use openkernel_model::{blend_corner, extrude, Profile};
    let points = [(0., 0.), (4., 0.), (4., 2.), (2., 2.), (2., 4.), (0., 4.)]
        .map(|(x, y)| Vec3::new(x, y, 0.) * 0.01);
    let part = extrude(
        &Profile::polygon(Vec3::Z, &points).unwrap(),
        Vec3::new(0.007, -0.004, 0.04),
    )
    .unwrap();
    let v = part
        .vertices()
        .find(|&v| part.position(v).distance(points[3]) < 1e-8)
        .unwrap();
    let e = part.edges_at(v);
    let out = blend_corner(&part, v, [(e[0], 0.002), (e[1], 0.003), (e[2], 0.004)]).unwrap();
    round_trip(&out, "B_SPLINE_SURFACE_WITH_KNOTS");
}

#[test]
fn variable_ring_through_xt_and_step() {
    use openkernel_geom::{Curve, KnotVector, NurbsCurve};
    use openkernel_model::{loft, LoftOptions};
    let section = |z| {
        let points = (0..15)
            .map(|i| {
                let t = std::f64::consts::TAU * ((i + 11) % 12) as f64 / 12.;
                let r = 0.02 + 0.005 * (3. * t).cos();
                Vec3::new(r * t.cos(), r * t.sin(), z)
            })
            .collect();
        let knots = KnotVector::new((0..19).map(|i| i as f64 - 3.).collect()).unwrap();
        Curve::Nurbs(NurbsCurve::new(3, knots, points, None).unwrap())
    };
    let body = loft(&[section(0.), section(0.03)], &LoftOptions::default()).unwrap();
    let edge = body.edges().next().unwrap();
    let rounded = blend_variable(&body, edge, [0.001, 0.0016]).unwrap();
    round_trip(&rounded, "B_SPLINE_SURFACE_WITH_KNOTS");
}

#[test]
fn curved_blend_stop_through_xt_and_step() {
    use openkernel_model::{cylinder, intersect};
    let blank = block(&Frame::world(), 0.04, 0.04, 0.07).unwrap();
    let drum = cylinder(
        &Frame::from_z(Vec3::X * (-0.04), Vec3::X).unwrap(),
        0.05,
        0.08,
    )
    .unwrap();
    let body = intersect(&blank, &drum).unwrap();
    let edge = body
        .edges()
        .find(|&e| {
            body.edge_ends(e).is_some_and(|pair| {
                pair.iter().all(|&v| {
                    let p = body.position(v);
                    (p.x - 0.02).abs() < 1e-10 && (p.y - 0.02).abs() < 1e-10
                })
            })
        })
        .unwrap();
    let rounded = blend_variable(&body, edge, [0.0025, 0.005]).unwrap();
    round_trip(&rounded, "B_SPLINE_SURFACE_WITH_KNOTS");
}

#[test]
fn tangent_stop_through_xt_and_step() {
    use openkernel_model::{
        extrude, Profile,
        ProfileSide::{Arc, Line},
    };
    let p = |x, y| Vec3::new(x, y, 0.) * 0.001;
    let profile = Profile::new(
        p(0., 0.),
        Vec3::Z,
        &[
            Line { to: p(80., 0.) },
            Arc {
                to: p(100., 20.),
                centre: p(80., 20.),
                anticlockwise: true,
            },
            Line { to: p(100., 50.) },
            Line { to: p(0., 50.) },
            Line { to: p(0., 0.) },
        ],
    )
    .unwrap();
    let stock = extrude(&profile, Vec3::Z * 0.03).unwrap();
    let edge = stock
        .edges()
        .find(|&e| {
            stock.edge_ends(e).unwrap().iter().all(|&v| {
                let q = stock.position(v);
                q.y.abs() < 1e-10 && q.z.abs() < 1e-10
            })
        })
        .unwrap();
    let rounded = blend_variable(&stock, edge, [0.002, 0.0032]).unwrap();
    round_trip(&rounded, "B_SPLINE_SURFACE_WITH_KNOTS");
}
