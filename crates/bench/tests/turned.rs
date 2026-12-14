use openkernel_corpus::{
    mesh::measure_closed,
    turned::{rounded_rim, tube},
};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{mass_properties, tessellate, FacetOptions};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::compare;

#[test]
fn rounded_and_hollow_blanks_survive_reflection_and_exchange() {
    for (expected, euler) in [(rounded_rim(), 2), (tube(), 0)] {
        let mut body = expected.body;
        for reflected in [false, true] {
            if reflected {
                let mirror = Transform::reflection(Vec3::ZERO, Vec3::new(2., -3., 1.)).unwrap();
                body.transform(&mirror);
            }
            let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
            let b = openkernel_xt::read_text(&xt).unwrap().remove(0);
            compare(&body, &b).unwrap();
            let step = write_text(&b, Schema::Ap214).unwrap();
            let part = read_text(&step).unwrap().remove(0);
            let m = mass_properties(&part).unwrap();
            assert!((m.volume - expected.volume).abs() < 1e-8, "{m:?}");
            assert!((m.area - expected.area).abs() < 1e-8, "{m:?}");
            let mesh = tessellate(&part, &FacetOptions::new(0.005, 0.15)).unwrap();
            let triangles: Vec<_> = mesh
                .triangles
                .iter()
                .map(|t| t.map(|i| i as usize))
                .collect();
            let stats = measure_closed(&mesh.points, &triangles).unwrap();
            assert_eq!(stats.euler, euler);
            assert!((stats.signed_volume / expected.volume - 1.).abs() < 0.01);
        }
    }
}
