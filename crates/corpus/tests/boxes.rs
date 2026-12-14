use openkernel_corpus::{
    boxes::{regularized, Operation::*},
    mesh::triangulate,
    signed_volume, tiled_cube,
};
use openkernel_math::{Frame, Vec3};
use openkernel_model::block;

#[test]
fn overlapping_touching_separated_and_coincident() {
    let a = block(&Frame::world(), 2., 2., 2.).unwrap();
    for (t, volume) in [(0., 8.), (1., 1.), (2., 0.), (3., 0.)] {
        let b = block(&Frame::at(Vec3::new(t, t, t)), 2., 2., 2.).unwrap();
        for (op, want) in [
            (Intersection, volume),
            (Union, 16. - volume),
            (Difference, 8. - volume),
        ] {
            let bodies = regularized(&a, &b, op, 1e-8).unwrap();
            let actual: f64 = bodies.iter().map(|b| signed_volume(b).unwrap()).sum();
            assert!((actual - want).abs() < 1e-10);
        }
    }
}
#[test]
fn through_hole_and_split() {
    let a = block(&Frame::world(), 4., 4., 4.).unwrap();
    for (width, parts, want) in [(2., 1, 48.), (6., 2, 32.)] {
        let b = block(&Frame::at(-Vec3::Z), 2., width, 6.).unwrap();
        let result = regularized(&a, &b, Difference, 0.).unwrap();
        assert_eq!(result.len(), parts);
        assert_eq!(
            result
                .iter()
                .map(|b| signed_volume(b).unwrap())
                .sum::<f64>(),
            want
        );
    }
}
#[test]
fn tolerance_and_mesh() {
    let a = block(&Frame::world(), 2., 2., 2.).unwrap();
    let b = block(&Frame::at(Vec3::new(2. + 1e-6, 0., 0.)), 2., 2., 2.).unwrap();
    assert_eq!(regularized(&a, &b, Union, 1e-7).unwrap().len(), 2);
    assert_eq!(regularized(&a, &b, Union, 1e-5).unwrap().len(), 1);
    let mesh = triangulate(&tiled_cube(4).unwrap()).unwrap();
    assert_eq!(mesh.triangles.len(), 192);
    assert_eq!(mesh.area(), 6.);
}

#[test]
fn enclosed_subtraction_keeps_both_shell_pairs() {
    let a = block(&Frame::world(), 6., 8., 10.).unwrap();
    let b = block(&Frame::at(Vec3::new(0.2, 1., 2.)), 1., 2., 3.).unwrap();
    let parts = regularized(&a, &b, Difference, 0.).unwrap();
    assert_eq!(parts.len(), 1);
    let result = &parts[0];
    assert_eq!(result.census().shells, 4);
    assert_eq!(
        result
            .regions()
            .filter(|&r| !result.region(r).solid)
            .count(),
        2
    );
    assert!((signed_volume(result).unwrap() - 474.).abs() < 1e-10);
    let text = openkernel_xt::write_text(&[result], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&text).unwrap().remove(0);
    openkernel_topo::compare(result, &copy).unwrap();
    assert!((signed_volume(&copy).unwrap() - 474.).abs() < 1e-10);
    assert!(regularized(&b, &a, Difference, 0.).unwrap().is_empty());
}
