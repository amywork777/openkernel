//! A straight rim can have equal endpoint normals and a large turn between them.
use openkernel_bench::panel::{panel, trimmed_panel};
use openkernel_geom::Surface;
use openkernel_model::{tessellate, FacetOptions};

#[test]
fn rational_roofs_control_gap_and_normal_turn_without_a_dense_global_grid() {
    for spans in [16, 48] {
        check_roof(panel(spans, true), [3500, 6600], false);
    }
}

#[test]
fn cropped_and_perforated_roofs_keep_their_trims() {
    check_roof(trimmed_panel(16, false), [2700, 5200], false);
    check_roof(trimmed_panel(48, true), [2600, 4900], true);
}

fn check_roof(body: openkernel_topo::Body, budgets: [usize; 2], window: bool) {
    let (face, roof) = body
        .faces()
        .find_map(
            |f| match body.surface(body.face(f).surface?).def.as_basic()? {
                Surface::Nurbs(s) => Some((f, s)),
                _ => None,
            },
        )
        .unwrap();
    for (chord, budget) in [0.0005, 0.00025].into_iter().zip(budgets) {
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
                assert!(gap <= chord, "gap {gap} > {chord}");
            };
            let [a, b, c] = points;
            let centre = (a + b + c) / 3.;
            check(centre);
            if window {
                let (u, v) = roof.parameters_of(centre);
                let aperture = 0.32 * 48.0..0.68 * 48.0;
                assert!(
                    !aperture.contains(&u) || !aperture.contains(&v),
                    "bridged aperture"
                );
            }
            for i in 0..3 {
                let j = (i + 1) % 3;
                assert!(normals[i].dot(normals[j]) >= opts.angle.cos());
                check((points[i] + points[j]) / 2.);
            }
        }
        assert!(seen);
    }
}
