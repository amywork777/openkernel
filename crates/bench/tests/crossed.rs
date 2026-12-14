use openkernel_corpus::turned::crossed_cylinders;
use openkernel_step::Schema;
use openkernel_topo::{check, compare};

#[test]
fn four_branches_between_two_tangencies() {
    let expected = crossed_cylinders();
    let body = &expected.body;
    assert!(check(body).is_empty());
    let file = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&file).unwrap().remove(0);
    compare(body, &copy).unwrap();
    let step = openkernel_step::write_text(&copy, Schema::Ap214).unwrap();
    let restored = openkernel_step::read_text(&step).unwrap().remove(0);
    assert_eq!(restored.census(), body.census());
    for b in [body, &restored] {
        assert_eq!(b.census().faces, 4);
        assert_eq!(b.census().vertices, 2);
        assert_eq!(b.census().edges, 4);
        for e in b.edges() {
            let r = b.edge_interval(e).unwrap();
            let curve = b.edge_curve(e).unwrap().0;
            let p = curve.point((r.start + r.end) * 0.5);
            assert!((p.x.abs() - 1.).abs() < 1e-12 && (p.z.abs() - 1.).abs() < 1e-12);
        }
    }
}
#[test]
fn crossed_mass() {
    let expected = crossed_cylinders();
    let m = openkernel_model::mass_properties(&expected.body).unwrap();
    assert!((m.volume - expected.volume).abs() < 1e-7);
    assert!((m.area - expected.area).abs() < 1e-7);
    assert!(m.centre.norm() < 1e-7);
    for (i, k) in [112., 128., 112.].into_iter().enumerate() {
        assert!((m.inertia[i][i] - k / 45.).abs() < 1e-7);
    }
}

#[test]
fn tangency_fans_remain_watertight() {
    use openkernel_corpus::mesh::measure_closed;
    use openkernel_model::{tessellate, FacetOptions};
    let expected = crossed_cylinders();
    let mesh = tessellate(&expected.body, &FacetOptions::new(0.005, 0.15)).unwrap();
    let triangles: Vec<_> = mesh
        .triangles
        .iter()
        .map(|t| t.map(|v| v as usize))
        .collect();
    let stats = measure_closed(&mesh.points, &triangles).unwrap();
    assert_eq!(stats.euler, 2);
    assert!((stats.area / expected.area - 1.).abs() < 0.01, "{stats:?}");
    assert!(
        (stats.signed_volume / expected.volume - 1.).abs() < 0.02,
        "{stats:?}"
    );
}
