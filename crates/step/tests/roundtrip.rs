use openkernel_math::Frame;
use openkernel_model::{block, cylinder, sphere};
use openkernel_step::{part21, write_text, Schema};

#[test]
fn closed_shells() {
    let frame = Frame::world();
    for b in [
        sphere(&frame, 2.).unwrap(),
        cylinder(&frame, 2., 3.).unwrap(),
        block(&frame, 2., 3., 4.).unwrap(),
    ] {
        for schema in [Schema::Ap203, Schema::Ap214] {
            let text = write_text(&b, schema).unwrap();
            let document = part21::parse(&text).unwrap();
            let count = |name: &str| {
                document
                    .data
                    .values()
                    .flatten()
                    .filter(|r| r.name == name)
                    .count()
            };
            assert_eq!(count("ADVANCED_FACE"), b.census().faces);
            assert_eq!(count("EDGE_CURVE"), b.census().edges);
            assert_eq!(count("ORIENTED_EDGE"), b.census().fins);
            assert_eq!(count("MANIFOLD_SOLID_BREP"), 1);
        }
    }
}

#[test]
fn restored_geometry_and_topology() {
    use openkernel_math::Vec3;
    use openkernel_step::read_text;
    let f = Frame::from_z(Vec3::new(3., 2., 1.), Vec3::new(0., 1., 1.)).unwrap();
    let frustum = openkernel_xt::read_text(include_str!("../../../xt/tests/corpus/frustum.x_t"))
        .unwrap()
        .remove(0);
    let torus = openkernel_xt::read_text(include_str!("../../../xt/tests/corpus/torus.x_t"))
        .unwrap()
        .remove(0);
    for b in [
        block(&f, 1., 2., 3.).unwrap(),
        sphere(&f, 1.5).unwrap(),
        cylinder(&f, 3., 2.).unwrap(),
        frustum,
        torus,
    ] {
        for schema in [Schema::Ap203, Schema::Ap214] {
            let file = write_text(&b, schema).unwrap();
            let restored = read_text(&file).unwrap();
            assert_eq!(restored.len(), 1);
            let copy = &restored[0];
            assert_eq!(copy.census(), b.census());
            for (a, z) in b.faces().zip(copy.faces()) {
                let n = b.face_normal(a, 0.5, 0.1).unwrap();
                assert!(n.distance(copy.face_normal(z, 0.5, 0.1).unwrap()) < 1e-10);
            }
            for a in b.vertices() {
                assert!(copy
                    .vertices()
                    .any(|v| copy.position(v).distance(b.position(a)) < 1e-10));
            }
            assert!(openkernel_xt::write_text(&[copy], &Default::default()).is_ok());
        }
    }
}

#[test]
fn units_and_broken_references() {
    use openkernel_step::read_text;
    let b = block(&Frame::world(), 2., 4., 6.).unwrap();
    let file = write_text(&b, Schema::Ap214)
        .unwrap()
        .replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)");
    let scaled = read_text(&file).unwrap();
    assert!(scaled[0]
        .vertices()
        .all(|v| (scaled[0].position(v).x.abs() - 0.001).abs() < 1e-12));
    assert!(read_text(&file.replace("CLOSED_SHELL", "OPEN_SHELL")).is_err());
    assert!(read_text(&file.replace("VERTEX_POINT('',#", "VERTEX_POINT('',#999")).is_err());
    assert!(read_text(&file.replace(".MILLI.", ".UNKNOWN.")).is_err());
}
