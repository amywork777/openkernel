//! Already opened discovery regressions, not independent holdout cases.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cone, cylinder, intersect, sphere, tessellate, unite, FacetOptions,
};
use openkernel_topo::check;

fn verify_fixture(text: &str) {
    let values: Vec<f64> = text
        .split_whitespace()
        .map(|s| s.parse().unwrap())
        .collect();
    let mut it = values.into_iter();
    let n = it.next().unwrap() as usize;
    let mode = it.next().unwrap() as usize;
    let radius = it.next().unwrap();
    let origin = Vec3::new(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
    let axis = Vec3::new(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
    let frame = Frame::from_z(origin, axis).unwrap();
    let mut walls = Vec::new();
    for _ in 0..n {
        let kind = it.next().unwrap() as usize;
        let normal = frame.vector(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let tangent = frame.vector(it.next().unwrap(), it.next().unwrap(), it.next().unwrap());
        let r = it.next().unwrap();
        let slope = it.next().unwrap();
        let wall = match kind {
            0 => sphere(&Frame::at(origin - normal * r), r),
            1 => cylinder(
                &Frame::from_z(origin - normal * r - tangent * (3. * r), tangent).unwrap(),
                r,
                6. * r,
            ),
            _ => {
                let alpha: f64 = slope.atan();
                let a = tangent * alpha.cos() - normal * alpha.sin();
                let radial = normal * alpha.cos() + tangent * alpha.sin();
                let centre = origin - radial * r;
                let height = 6. * r;
                cone(
                    &Frame::from_z(centre - a * (height / 2.), a).unwrap(),
                    r - slope * height / 2.,
                    r + slope * height / 2.,
                    height,
                )
            }
        };
        walls.push(wall.unwrap());
    }
    let initial = if mode == 0 {
        intersect(&walls[0], &walls[1])
    } else {
        unite(&walls[0], &walls[1])
    }
    .unwrap();
    let source = walls[2..]
        .iter()
        .fold(initial, |b, w| intersect(&b, w).unwrap());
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

#[test]
fn finite_generated_rail_keeps_separate_centres_at_a_g1_seam() {
    verify_fixture(include_str!("fixtures/clamped_seam_spheres.txt"));
}

#[test]
fn split_parent_cells_keep_the_full_fan_wall_certificate() {
    verify_fixture(include_str!("fixtures/clamped_seam_cylinders.txt"));
}

#[test]
fn successive_centre_collisions_preserve_the_surviving_g1_rail() {
    verify_fixture(include_str!("fixtures/successive_centre_collisions.txt"));
}

#[test]
fn signed_endpoint_continuation_keeps_generated_seam_rails_distinct() {
    for fixture in [
        include_str!("fixtures/continued_seam_cylinders.txt"),
        include_str!("fixtures/continued_seam_cones.txt"),
        include_str!("fixtures/continued_seam_mixed.txt"),
    ] {
        verify_fixture(fixture);
    }
}

#[test]
fn existing_carrier_survives_a_non_normal_section_chart() {
    verify_fixture(include_str!("fixtures/preserved_seam_carrier.txt"));
}
