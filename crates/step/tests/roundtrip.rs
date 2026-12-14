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
