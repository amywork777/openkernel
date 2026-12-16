use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{
    block, contains_point, copy_under, cylinder, intersect, mass_properties, split_by_plane,
    subtract, tessellate, torus, unite, Enclosure, FacetOptions,
};
use openkernel_topo::{check, Body, BodyKind};
use std::f64::consts::PI;

fn verify(body: &Body, volume: f64, solids: usize, voids: usize) {
    assert_eq!(body.kind(), BodyKind::General);
    assert!(body.is_volume_boundary());
    assert_eq!(check(body), []);
    assert_eq!(
        body.regions().filter(|&r| body.region(r).solid).count(),
        solids
    );
    assert_eq!(
        body.regions().filter(|&r| !body.region(r).solid).count(),
        voids
    );
    let mass = mass_properties(body).unwrap();
    assert!(
        (mass.volume / volume - 1.).abs() < 1e-8,
        "{} != {volume}",
        mass.volume
    );
    let mesh = tessellate(body, &FacetOptions::new(0.002, 0.15)).unwrap();
    assert!(mesh.is_balanced(), "boundary has unmatched triangle sides");
    assert!((mesh.volume() / volume - 1.).abs() < 0.01);
}

#[test]
fn a_bridged_line_contact_has_one_material_region_and_four_radial_fins() {
    let a = cylinder(&Frame::world(), 1., 3.).unwrap();
    let b = cylinder(&Frame::at(Vec3::X * 2.), 1., 3.).unwrap();
    let bridge = block(&Frame::at(Vec3::new(1., 0., -0.2)), 4., 2., 0.4).unwrap();
    let volume = 3.2 + 5.6 * PI;
    for t in [
        Transform::IDENTITY,
        Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), 0.7)
            .unwrap()
            .then(&Transform::translation(Vec3::new(4., -2., 3.))),
        Transform::reflection(Vec3::ZERO, Vec3::new(1., 2., 3.)).unwrap(),
    ] {
        let a = copy_under(&a, &t);
        let b = copy_under(&b, &t);
        let bridge = copy_under(&bridge, &t);
        let u = unite(&unite(&a, &bridge).unwrap(), &b).unwrap();
        verify(&u, volume, 1, 1);
        assert!(u.edges().any(|e| u.edge(e).fins.len() == 4));
        assert!(matches!(
            contains_point(&u, t.point(Vec3::new(1., 0., 1.))).unwrap(),
            Enclosure::On(_)
        ));
        assert_eq!(
            contains_point(&u, t.point(Vec3::new(1., 0.01, 1.))).unwrap(),
            Enclosure::Outside
        );
        verify(&unite(&u, &u).unwrap(), volume, 1, 1);
        let held = intersect(&u, &a).unwrap();
        assert_eq!(check(&held), []);
        assert!((mass_properties(&held).unwrap().volume - 3. * PI).abs() < 1e-8);
        let cut = subtract(&u, &b).unwrap();
        assert_eq!(check(&cut), []);
        assert!((mass_properties(&cut).unwrap().volume - (volume - 3. * PI)).abs() < 1e-8);
        let split = split_by_plane(&u, t.point(Vec3::Z), t.vector(Vec3::Z)).unwrap();
        let combined = mass_properties(&split.above.unwrap()).unwrap().volume
            + mass_properties(&split.below.unwrap()).unwrap().volume;
        assert!((combined - volume).abs() < 1e-8);
    }
}

#[test]
fn a_circular_pinch_keeps_the_cavity_separate_from_the_exterior() {
    let outer = torus(&Frame::world(), 3., 1.).unwrap();
    let inner = torus(&Frame::at(Vec3::Z * 0.4), 3.3, 0.5).unwrap();
    let cut = subtract(&outer, &inner).unwrap();
    verify(&cut, 4.35 * PI * PI, 1, 2);
    assert!(cut.edges().any(|e| cut.edge(e).fins.len() == 4));
    assert_eq!(
        contains_point(&cut, Vec3::new(3.3, 0., 0.4)).unwrap(),
        Enclosure::Outside
    );
    assert_eq!(
        contains_point(&cut, Vec3::new(3., 0., -0.5)).unwrap(),
        Enclosure::Inside
    );
    let filled = unite(&cut, &inner).unwrap();
    assert!((mass_properties(&filled).unwrap().volume - 6. * PI * PI).abs() < 1e-8);
    assert_eq!(check(&filled), []);
}

#[test]
fn a_tangent_bore_has_four_sheet_edges_without_open_boundaries() {
    let outer = cylinder(&Frame::world(), 2., 4.).unwrap();
    let inner = cylinder(&Frame::at(Vec3::new(1., 0., -1.)), 1., 6.).unwrap();
    verify(&subtract(&outer, &inner).unwrap(), 12. * PI, 1, 1);
    let slab = block(&Frame::world(), 6., 6., 2.).unwrap();
    let bore = cylinder(
        &Frame::from_z(Vec3::new(-4., 0., 1.), Vec3::X).unwrap(),
        1.,
        8.,
    )
    .unwrap();
    verify(&subtract(&slab, &bore).unwrap(), 72. - 6. * PI, 2, 1);
}

#[test]
fn vertex_pinches_can_become_part_of_one_connected_material_region() {
    let a = cylinder(&Frame::at(-Vec3::Z * 2.), 1., 4.).unwrap();
    let b = cylinder(&Frame::from_z(-Vec3::X * 2., Vec3::X).unwrap(), 1., 4.).unwrap();
    let cut = subtract(&a, &b).unwrap();
    verify(&cut, 4. * PI - 16. / 3., 2, 1);
    assert_eq!(cut.region(cut.exterior()).shells.len(), 1);
    assert!(cut.edges().all(|e| cut.edge(e).fins.len() == 2));
    let bridge = block(&Frame::at(Vec3::new(0.8, 0., -2.)), 1., 3., 4.).unwrap();
    let joined = unite(&cut, &bridge).unwrap();
    assert_eq!(check(&joined), []);
    assert_eq!(joined.kind(), BodyKind::General);
    assert_eq!(
        joined.regions().filter(|&r| joined.region(r).solid).count(),
        1
    );
    assert!(tessellate(&joined, &FacetOptions::new(0.002, 0.15))
        .unwrap()
        .is_balanced());
}

#[test]
fn tangent_bore_clipping_and_cap_mesh_are_invariant_under_pose_and_scale() {
    let mut cases = Vec::new();
    for size in [0.004, 0.1, 2.] {
        for angle in [0.33, 1.84, 2.47] {
            cases.push((size, 3. * size, angle, Vec3::new(0.3, -0.2, 3.) * size));
        }
    }
    // Oblique cap seams must use the same mesh endpoint as their shared
    // topological vertex, even when independently inverted UVs differ.
    cases.push((
        0.3153078456059734,
        0.7865101264224726,
        0.33159281582607725,
        Vec3::new(
            -0.1436978177152305,
            -0.07169559505727503,
            0.7865101264224726,
        ),
    ));
    // The cylindrical face uses the contact generator in both directions.
    // A reference taken beside that seam can fall between its slightly
    // different periodic projections after a rigid transform.
    for delta in [-1e-7, 0., 1e-7] {
        cases.push((
            0.05541346613387891,
            0.13298102539160564,
            1.5199019107426721 + delta,
            Vec3::new(
                -0.00606426846001114,
                -0.016025453471200667,
                0.13298102539160564,
            ),
        ));
    }
    // A transformed circle/cylinder double root must not turn into two
    // vertices enclosing a spurious arc just above linear resolution.
    cases.push((
        0.2833553287867539,
        0.8301165101737952,
        2.2801373138903593,
        Vec3::new(0.12510962903779773, 0.12415625684036611, 0.8301165101737952),
    ));
    for (size, height, angle, shift) in cases {
        let pose = Transform::rotation(Vec3::ZERO, Vec3::new(1., 2., 3.), angle)
            .unwrap()
            .then(&Transform::translation(shift));
        let a = copy_under(
            &cylinder(&Frame::world(), 2. * size, height).unwrap(),
            &pose,
        );
        let b = copy_under(
            &cylinder(&Frame::at(Vec3::new(size, 0., -height)), size, 3. * height).unwrap(),
            &pose,
        );
        let cut = subtract(&a, &b).unwrap();
        assert_eq!(cut.kind(), BodyKind::General);
        assert_eq!(check(&cut), []);
        assert!(cut.edges().any(|e| cut.edge(e).fins.len() == 4));
        let expected = 3. * PI * size * size * height;
        assert!((mass_properties(&cut).unwrap().volume / expected - 1.).abs() < 1e-8);
        let mesh = tessellate(&cut, &FacetOptions::new(size * 0.0005, 0.14)).unwrap();
        assert!(mesh.is_balanced());
        assert!((mesh.volume() / expected - 1.).abs() < 0.01);
    }
}
