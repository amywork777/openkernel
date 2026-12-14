use openkernel_corpus::{
    mesh::{measure_closed, triangulate},
    tiled_cube,
};

#[test]
fn watertightness_is_more_than_an_area_test() {
    let mesh = triangulate(&tiled_cube(2).unwrap()).unwrap();
    let check = |faces: &[[usize; 3]]| measure_closed(&mesh.points, faces);
    let stats = check(&mesh.triangles).unwrap();
    assert_eq!(stats.euler, 2);
    assert_eq!(stats.area, 6.);
    assert!((stats.signed_volume - 1.).abs() < 1e-12);
    assert!(check(&mesh.triangles[1..]).is_err());
    let mut faces = mesh.triangles.clone();
    faces[0].swap(1, 2);
    assert!(check(&faces).is_err());
    faces[0] = [1, 1, 1];
    assert!(check(&faces).is_err());
    faces[0] = [0, 1, usize::MAX];
    assert!(check(&faces).is_err());
    let mut inverted = mesh.triangles.clone();
    for t in &mut inverted {
        t.swap(0, 1);
    }
    assert!((check(&inverted).unwrap().signed_volume + 1.).abs() < 1e-12);
}

#[test]
fn disjoint_closed_components_cannot_share_a_single_vertex() {
    use openkernel_math::Vec3;
    let points = [
        Vec3::ZERO,
        Vec3::X,
        Vec3::Y,
        Vec3::Z,
        -Vec3::X,
        -Vec3::Y,
        -Vec3::Z,
    ];
    let faces = [
        [0, 2, 1],
        [0, 1, 3],
        [0, 3, 2],
        [1, 2, 3],
        [0, 4, 5],
        [0, 6, 4],
        [0, 5, 6],
        [4, 6, 5],
    ];
    assert!(measure_closed(&points, &faces[..4]).is_ok());
    assert!(measure_closed(&points, &faces[4..]).is_ok());
    assert!(measure_closed(&points, &faces).is_err());
}
