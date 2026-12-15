//! A straight rim can have equal endpoint normals and a large turn between them.
use openkernel_bench::panel::panel;
use openkernel_geom::Surface;
use openkernel_model::{tessellate, FacetOptions};

#[test]
fn rational_roofs_control_gap_and_normal_turn_without_a_dense_global_grid() {
    for spans in [16, 48] {
        let body = panel(spans, true);
        let (face, roof) = body
            .faces()
            .find_map(
                |f| match body.surface(body.face(f).surface?).def.as_basic()? {
                    Surface::Nurbs(s) => Some((f, s)),
                    _ => None,
                },
            )
            .unwrap();
        for (chord, budget) in [(0.0005, 3500), (0.00025, 6600)] {
            let opts = FacetOptions::new(chord, 0.2);
            let mesh = tessellate(&body, &opts).unwrap();
            assert!(mesh.is_closed());
            assert!(
                mesh.triangles.len() <= budget,
                "{} triangles",
                mesh.triangles.len()
            );
            let mut seen = false;
            for (triangle, &f) in mesh.triangles.iter().zip(&mesh.faces) {
                if f != face {
                    continue;
                }
                seen = true;
                let points = triangle.map(|i| mesh.points[i as usize]);
                let normals = points.map(|p| {
                    let (u, v) = roof.parameters_of(p);
                    roof.normal(u, v).unwrap()
                });
                let check = |p| {
                    let (u, v) = roof.parameters_of(p);
                    let gap = roof.point(u, v).distance(p);
                    assert!(gap <= chord, "{spans} spans, gap {gap} > {chord}");
                };
                let [a, b, c] = points;
                check((a + b + c) / 3.);
                for i in 0..3 {
                    let j = (i + 1) % 3;
                    assert!(normals[i].dot(normals[j]) >= opts.angle.cos());
                    check((points[i] + points[j]) / 2.);
                }
            }
            assert!(seen);
        }
    }
}
