//! Regression from the already opened randomized discovery set, not a holdout.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{blend_edges, cone, intersect, tessellate, unite, FacetOptions};
use openkernel_topo::check;

#[test]
fn consumed_conical_centre_edge_changes_adjacency_without_reversing_the_guide() {
    let values: Vec<f64> = include_str!("fixtures/reversed_centre_cones.txt")
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    let n = values[0] as usize;
    assert_eq!(values[1], 1.);
    let radius = values[2];
    let origin = Vec3::new(values[3], values[4], values[5]);
    let frame = Frame::from_z(origin, Vec3::new(values[6], values[7], values[8])).unwrap();
    let walls: Vec<_> = (0..n)
        .map(|i| {
            let p = &values[9 + i * 9..9 + (i + 1) * 9];
            assert_eq!(p[0], 2.);
            let normal = frame.vector(p[1], p[2], p[3]);
            let tangent = frame.vector(p[4], p[5], p[6]);
            let r = p[7];
            let slope = p[8];
            let alpha = slope.atan();
            let axis = tangent * alpha.cos() - normal * alpha.sin();
            let radial = normal * alpha.cos() + tangent * alpha.sin();
            let centre = origin - radial * r;
            let height = 6. * r;
            cone(
                &Frame::from_z(centre - axis * (height / 2.), axis).unwrap(),
                r - slope * height / 2.,
                r + slope * height / 2.,
                height,
            )
            .unwrap()
        })
        .collect();
    let source = walls[2..]
        .iter()
        .fold(unite(&walls[0], &walls[1]).unwrap(), |b, w| {
            intersect(&b, w).unwrap()
        });
    assert!(check(&source).is_empty());
    let saved = source.clone();
    let result = blend_edges(&source, &source.edges().collect::<Vec<_>>(), radius).unwrap();
    openkernel_topo::compare(&source, &saved).unwrap();
    assert!(check(&result).is_empty());
    assert_eq!(
        result.regions().filter(|&r| result.region(r).solid).count(),
        1
    );
    assert!(tessellate(&result, &FacetOptions::new(radius * 0.1, 0.15))
        .unwrap()
        .is_closed());
    for edge in result.edges() {
        let faces = result.faces_of_edge(edge);
        assert_eq!(faces.len(), 2);
        let (curve, _) = result.edge_curve(edge).unwrap();
        let span = result.edge_interval(edge).unwrap();
        for i in 0..=24 {
            let point = curve.point(span.at(i as f64 / 24.));
            let normals: Vec<_> = faces
                .iter()
                .map(|&f| {
                    let surface = result
                        .surface(result.face(f).surface.unwrap())
                        .def
                        .as_basic()
                        .unwrap();
                    let (u, v) = surface.parameters_of(point);
                    assert!(surface.point(u, v).distance(point) <= result.res_linear());
                    result.face_normal(f, u, v).unwrap()
                })
                .collect();
            assert!(normals[0].distance(normals[1]) < 2e-5);
        }
    }
}
