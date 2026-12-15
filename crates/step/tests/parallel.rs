#![cfg(feature = "rayon")]

use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, mass_properties};
use openkernel_step::{read_text, write_parts, Schema};

#[test]
fn products_and_failures_stay_in_record_order() {
    let parts: Vec<_> = (0..64)
        .map(|i| block(&Frame::at(Vec3::X * i as f64), 0.7, 0.2, 0.4).unwrap())
        .collect();
    let text = write_parts(&parts.iter().collect::<Vec<_>>(), Schema::Ap214).unwrap();
    assert!(text.len() > 128 * 1024);
    let bad = text
        .replacen("MANIFOLD_SOLID_BREP", "MAPPED_ITEM", 1)
        .replacen("MANIFOLD_SOLID_BREP", "CSG_SOLID", 1);
    for n in [1, 2, 4] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        let result = pool.install(|| read_text(&text)).unwrap();
        assert_eq!(result.len(), parts.len());
        for (i, b) in result.iter().enumerate() {
            assert!((mass_properties(b).unwrap().centre.x - i as f64).abs() < 1e-8);
        }
        assert!(
            matches!(pool.install(||read_text(&bad)),Err(openkernel_step::Error::Unsupported(name)) if name=="MAPPED_ITEM")
        );
    }
}
