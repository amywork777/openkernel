#![cfg(feature = "rayon")]

use openkernel_math::{Frame, Vec3};
use openkernel_model::block;
use openkernel_xt::{read_text, write_text};

#[test]
fn multipart_order_survives_nested_pool_use() {
    let parts: Vec<_> = (0..128)
        .map(|i| block(&Frame::at(Vec3::X * i as f64), 0.7, 0.2, 0.4).unwrap())
        .collect();
    let text = write_text(&parts.iter().collect::<Vec<_>>(), &Default::default()).unwrap();
    assert!(text.len() > 256 * 1024);
    for n in [1, 2, 4] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap();
        let result = pool.install(|| read_text(&text)).unwrap();
        assert_eq!(result.len(), parts.len());
        for (a, b) in parts.iter().zip(result) {
            openkernel_topo::compare(a, &b).unwrap();
        }
    }
}
