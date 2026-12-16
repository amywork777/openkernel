//! Zero-volume contact retains independently closed material regions.
use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    block, cone, copy_under, cylinder, intersect, linear_pattern, mass_properties, split_by_plane,
    subtract, tessellate, torus, unite, BooleanError, FacetOptions,
};
use openkernel_topo::{check, Body};
use std::f64::consts::PI;
fn mass(b: &Body) -> openkernel_model::MassProperties {
    mass_properties(b).unwrap()
}
fn regions(b: &Body) -> usize {
    b.regions().filter(|&r| b.region(r).solid).count()
}
fn verify(b: &Body, v: f64, a: f64, n: usize) {
    assert_eq!(check(b), []);
    assert_eq!(regions(b), n);
    let m = mass(b);
    assert!((m.volume / v - 1.).abs() < 1e-8, "{} != {v}", m.volume);
    assert!((m.area / a - 1.).abs() < 1e-8);
    let mesh = tessellate(b, &FacetOptions::new(0.001, 0.12)).unwrap();
    assert!(mesh.is_closed());
    assert!((mesh.volume() / v - 1.).abs() < 0.01);
}
#[test]
fn tangent_regions_survive_transform_repetition_and_subsequent_booleans() {
    let a = cylinder(&Frame::world(), 1., 3.).unwrap();
    let b = cylinder(&Frame::at(Vec3::X * 2.), 1., 3.).unwrap();
    for t in [
        Transform::IDENTITY,
        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.71)
            .unwrap()
            .then(&Transform::translation(Vec3::new(4., -2., 7.))),
        Transform::reflection(Vec3::ZERO, Vec3::new(1., 2., 3.)).unwrap(),
    ] {
        let a = copy_under(&a, &t);
        let b = copy_under(&b, &t);
        let u = unite(&a, &b).unwrap();
        verify(&u, 6. * PI, 16. * PI, 2);
        let m = mass(&u);
        assert!(m.centre.distance(t.point(Vec3::new(1., 0., 1.5))) < 1e-9);
        use openkernel_model::{contains_point, Enclosure};
        assert!(matches!(
            contains_point(&u, t.point(Vec3::new(1., 0., 1.5))).unwrap(),
            Enclosure::On(_)
        ));
        assert_eq!(
            contains_point(&u, t.point(Vec3::new(1., 0.01, 1.5))).unwrap(),
            Enclosure::Outside
        );
        for x in [0.999, 1.001] {
            assert_eq!(
                contains_point(&u, t.point(Vec3::new(x, 0., 1.5))).unwrap(),
                Enclosure::Inside
            );
        }
        verify(&unite(&u, &a).unwrap(), 6. * PI, 16. * PI, 2);
        verify(&subtract(&u, &a).unwrap(), 3. * PI, 8. * PI, 1);
        verify(&intersect(&u, &a).unwrap(), 3. * PI, 8. * PI, 1);
        let split = split_by_plane(&u, t.point(Vec3::Z * 1.5), t.vector(Vec3::Z)).unwrap();
        verify(&split.below.unwrap(), 3. * PI, 10. * PI, 2);
        assert!(matches!(intersect(&a, &b), Err(BooleanError::Empty)));
    }
    let row = linear_pattern(&a, Vec3::X * 2., 5).unwrap();
    verify(&row, 15. * PI, 40. * PI, 5);
}
#[test]
fn conical_generator_touching_a_plane() {
    let conical = cone(&Frame::world(), 2., 0., 4.).unwrap();
    let normal = Vec3::new(1., 0., 0.5).normalized().unwrap();
    let axis = normal.cross(Vec3::Y);
    let frame = Frame::new(Vec3::X * 2. + normal * 2. - axis, axis, normal).unwrap();
    let wall = block(&frame, 4., 4., 7.).unwrap();
    let u = unite(&conical, &wall).unwrap();
    let a = mass(&conical);
    let b = mass(&wall);
    verify(&u, a.volume + b.volume, a.area + b.area, 2);
}
#[test]
fn circular_contact_regions_have_additive_boundary_area() {
    let a = torus(&Frame::world(), 3., 1.).unwrap();
    let b = cylinder(&Frame::at(-Vec3::Z * 2.), 2., 4.).unwrap();
    let x = mass(&a);
    let y = mass(&b);
    let u = unite(&a, &b).unwrap();
    verify(&u, x.volume + y.volume, x.area + y.area, 2);
}

#[test]
fn a_contact_inside_one_connected_region_has_general_topology() {
    let a = cylinder(&Frame::world(), 1., 3.).unwrap();
    let b = cylinder(&Frame::at(Vec3::X * 2.), 1., 3.).unwrap();
    let bridge = block(&Frame::at(Vec3::new(1., 0., -0.2)), 4., 2., 0.4).unwrap();
    let connected = unite(&a, &bridge).unwrap();
    let pinched = unite(&connected, &b).unwrap();
    assert_eq!(check(&pinched), []);
    assert_eq!(pinched.kind(), openkernel_topo::BodyKind::General);
    assert!(pinched.edges().any(|e| pinched.edge(e).fins.len() == 4));
}
