//! Constant-radius fillet acceptance, including the three-edge corners.
use openkernel_corpus::{mesh::measure_closed, rounded::rounded_box};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, tessellate, FacetOptions};
use openkernel_topo::{check, compare};

#[test]
fn rolling_ball_corners_round_trip_and_mesh() {
    let expected = rounded_box();
    let mut body = expected.body;
    let c = body.census();
    assert_eq!((c.faces, c.edges, c.vertices), (26, 48, 24));
    let mut centre = Vec3::Z * 5.;
    for mirrored in [false, true] {
        if mirrored {
            let reflection = Transform::reflection(Vec3::ZERO, Vec3::new(2., 1., -3.)).unwrap();
            body.transform(&reflection);
            centre = reflection.point(centre);
        }
        assert!(check(&body).is_empty(), "{:?}", check(&body));
        let file = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
        compare(&body, &copy).unwrap();
        let text = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
        let step = openkernel_step::read_text(&text).unwrap().remove(0);
        for edge in step.edges() {
            let neighbors = step.faces_of_edge(edge);
            assert_eq!(neighbors.len(), 2);
            let t = step.edge_interval(edge).unwrap();
            for fraction in [0., 0.25, 0.5, 0.75, 1.] {
                let p = step.edge_curve(edge).unwrap().0.point(t.at(fraction));
                let normal = |f| {
                    let id = step.face(f).surface.unwrap();
                    let surface = step.surface(id).def.as_basic().unwrap();
                    surface.normal_near(p).unwrap() * step.face_orientation(f).unwrap().sign()
                };
                assert!(normal(neighbors[0]).distance(normal(neighbors[1])) < 1e-10);
            }
        }
        let m = mass_properties(&step).unwrap();
        assert!(
            (m.volume - expected.volume).abs() < 1e-7,
            "{m:?} expected {} {}",
            expected.volume,
            expected.area
        );
        assert!((m.area - expected.area).abs() < 1e-7);
        assert!(m.centre.distance(centre) < 1e-7);
        let mesh = tessellate(&step, &FacetOptions::new(0.005, 0.15)).unwrap();
        let tris: Vec<_> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|k| k as usize))
            .collect();
        let stats = measure_closed(&mesh.points, &tris).unwrap();
        assert_eq!(stats.euler, 2);
        assert!((stats.signed_volume / expected.volume - 1.).abs() < 0.005);
    }
}

#[test]
fn hollow_parallel_boxes_preserve_the_inner_skin() {
    use openkernel_corpus::rounded::parallel_box;
    use openkernel_model::subtract;
    for (outer, inner) in [(1., 0.5), (1.25, 1.), (1., 0.99), (1., 0.999), (1., 0.9999)] {
        let outside = parallel_box(outer);
        let inside = parallel_box(inner);
        let volume = outside.volume - inside.volume;
        let area = outside.area + inside.area;
        let wall = subtract(&outside.body, &inside.body)
            .unwrap_or_else(|e| panic!("r={outer} {inner}: {e:?}"));
        verify_wall(wall, outer, inner, volume, area);
    }
}

#[test]
fn direct_rounded_shells() {
    for (outer, inner) in [(1., 0.5), (1.25, 1.), (1., 0.99), (1., 0.999), (1., 0.9999)] {
        let expected = openkernel_corpus::rounded::parallel_wall(outer, inner);
        let blank = openkernel_corpus::rounded::parallel_box(outer);
        let wall = openkernel_model::hollow(&blank.body, outer - inner, &[])
            .unwrap_or_else(|e| panic!("hollow {outer} {inner}: {e:?}"));
        verify_wall(wall, outer, inner, expected.volume, expected.area);
    }
}

#[test]
fn thin_rounded_walls_without_a_boolean() {
    for inner in [0.99, 0.999, 0.9999] {
        let expected = openkernel_corpus::rounded::parallel_wall(1., inner);
        verify_wall(expected.body, 1., inner, expected.volume, expected.area);
    }
}

fn verify_wall(wall: openkernel_topo::Body, outer: f64, inner: f64, volume: f64, area: f64) {
    assert!(check(&wall).is_empty(), "{:?}", check(&wall));
    let xt = openkernel_xt::write_text(&[&wall], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(&wall, &copy).unwrap();
    let part = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
    let mut pieces = openkernel_step::read_text(&part).unwrap();
    assert_eq!(pieces.len(), 1);
    let step = pieces.remove(0);
    for b in [&wall, &copy, &step] {
        assert_eq!(b.census().faces, 52);
        let m = mass_properties(b).unwrap();
        assert!((m.volume - volume).abs() < 1e-7, "{m:?} volume {volume}");
        assert!((m.area - area).abs() < 1e-7);
        assert!(m.centre.distance(Vec3::Z * 5.) < 1e-7);
        for edge in b.edges() {
            let t = b.edge_interval(edge).unwrap();
            let p = b.edge_curve(edge).unwrap().0.point(t.at(0.5));
            // Nearest point on the underlying sharp box.
            let q = Vec3::new(p.x.clamp(-2., 2.), p.y.clamp(-3., 3.), p.z.clamp(1., 9.));
            let d = p.distance(q);
            let sign = if (d - inner).abs() < 1e-8 {
                -1.
            } else {
                assert!((d - outer).abs() < 1e-8);
                1.
            };
            for f in b.faces_of_edge(edge) {
                let s = b
                    .surface(b.face(f).surface.unwrap())
                    .def
                    .as_basic()
                    .unwrap();
                let n = s.normal_near(p).unwrap() * b.face_orientation(f).unwrap().sign();
                assert!(n.distance((p - q) * (sign / d)) < 1e-8);
            }
        }
    }
    let mesh = tessellate(&step, &FacetOptions::new(0.002, 0.1)).unwrap();
    let tris: Vec<_> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|k| k as usize))
        .collect();
    let stats = measure_closed(&mesh.points, &tris).unwrap();
    assert_eq!(stats.euler, 4);
    assert!(
        (stats.signed_volume / volume - 1.).abs() < 0.01,
        "{} vs {volume}",
        stats.signed_volume
    );
}

#[test]
fn rational_edge_trims_cross_the_periodic_seam() {
    use openkernel_geom::{Circle, Curve, NurbsCurve, TrimmedCurve};
    use std::f64::consts::FRAC_PI_4;
    let mut b = rounded_box().body;
    let mut count = 0;
    for edge in b.edges().collect::<Vec<_>>() {
        let Some((Curve::Circle(c), sense)) = b.edge_curve(edge) else {
            continue;
        };
        // Move the rational seam halfway along the quarter turn. The
        // middle parameter of each quadratic span bisects its arc.
        let mid = (c.point(FRAC_PI_4) - c.centre).normalized().unwrap();
        let circle = Circle::new(c.centre, c.normal, mid, c.radius).unwrap();
        let rational = NurbsCurve::circle(&circle).unwrap();
        let trim =
            TrimmedCurve::new(Curve::Nurbs(rational), 7. * FRAC_PI_4, 9. * FRAC_PI_4).unwrap();
        let id = b.add_curve(Curve::Trimmed(trim), sense);
        b.set_edge_curve(edge, Some(id));
        count += 1;
    }
    assert_eq!(count, 24);
    let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(&b, &copy).unwrap();
    let file = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
    let result = openkernel_step::read_text(&file).unwrap().remove(0);
    let m = mass_properties(&result).unwrap();
    let expect = rounded_box();
    assert!((m.volume - expect.volume).abs() < 1e-7);
    assert!((m.area - expect.area).abs() < 1e-7);
}
