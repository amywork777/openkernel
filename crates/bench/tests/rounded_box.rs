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
