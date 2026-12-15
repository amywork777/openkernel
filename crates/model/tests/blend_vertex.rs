use openkernel_geom::Surface;
use openkernel_math::Frame;
use openkernel_model::{blend_edges, blend_vertex, block, mass_properties, tessellate};
use openkernel_topo::{check, compare};

#[test]
fn larger_primary_round_carries_the_other_two_around_a_torus() {
    let b = block(&Frame::world(), 4., 6., 5.).unwrap();
    let e = b
        .edges()
        .find(|&e| {
            let [a, c] = b.edge_ends(e).unwrap().map(|v| b.position(v));
            (a.z - c.z).abs() > 4.9
        })
        .unwrap();
    for v in b.edge_ends(e).unwrap() {
        let [big, r] = [1.2, 0.35];
        let rounded = blend_vertex(&b, v, e, [big, r]).unwrap();
        assert_eq!(check(&rounded), []);
        assert!(tessellate(&rounded, &Default::default())
            .unwrap()
            .is_closed());
        assert!(rounded.faces().any(|f| matches!(
            rounded
                .surface(rounded.face(f).surface.unwrap())
                .def
                .as_basic(),
            Some(Surface::Torus(_))
        )));
        // At depth t the two walls retreat by s = r - sqrt(2rt-t²).
        // The slice is (4-s)(6-s) less the corner loss for radius big-s.
        let c = 1. - std::f64::consts::FRAC_PI_4;
        let integral_s = c * r * r;
        let integral_s2 = (5. / 3. - std::f64::consts::FRAC_PI_2) * r * r * r;
        let expected =
            120. - 5. * c * big * big - (10. - 2. * c * big) * integral_s + (1. - c) * integral_s2;
        let volume = mass_properties(&rounded).unwrap().volume;
        assert!((volume - expected).abs() < 1e-8, "{volume} vs {expected}");
        let equal = blend_vertex(&b, v, e, [r; 2]).unwrap();
        compare(&equal, &blend_edges(&b, &b.edges_at(v), r).unwrap()).unwrap();
        assert!(blend_vertex(&b, v, e, [r, big]).is_err());
    }
    let other = b
        .vertices()
        .find(|v| !b.edge_ends(e).unwrap().contains(v))
        .unwrap();
    assert!(blend_vertex(&b, other, e, [1., 0.25]).is_err());
}
