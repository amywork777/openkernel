//! Trimmed toroidal blends remain regular when the unused tube crosses the axis.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, cylinder, hollow, mass_properties, offset_body, tessellate, torus, FacetOptions,
};
use openkernel_topo::check;
use std::f64::consts::PI;

// Integrate the squared meridian radius and its surface of revolution.
fn properties(radius: f64, height: f64, blend: f64) -> (f64, f64) {
    let c = radius - blend;
    let straight = height - 2.0 * blend;
    let volume = PI * radius * radius * straight
        + 2.0 * PI * (c * c * blend + c * PI * blend * blend / 2.0 + 2.0 * blend.powi(3) / 3.0);
    let area = 2.0 * PI * c * c
        + 2.0 * PI * radius * straight
        + 2.0 * PI * PI * c * blend
        + 4.0 * PI * blend * blend;
    (volume, area)
}

#[test]
fn wide_rims_blend_and_offset_without_closing_the_axis() {
    for scale in [0.001, 1.0] {
        for fraction in [0.49, 0.5, 0.51, 0.8] {
            let (r, h, b) = (scale, 4.0 * scale, fraction * scale);
            let frame =
                Frame::from_z(Vec3::new(0.7, -0.4, 0.9) * scale, Vec3::new(1.0, 2.0, 3.0)).unwrap();
            let rod = cylinder(&frame, r, h).unwrap();
            let rounded = blend_edges(&rod, &rod.edges().collect::<Vec<_>>(), b).unwrap();
            for by in [-0.1 * scale, 0.0, 0.2 * scale] {
                let body = offset_body(&rounded, by).unwrap();
                assert_eq!(check(&body), []);
                let (v, a) = properties(r + by, h + 2.0 * by, b + by);
                let mass = mass_properties(&body).unwrap();
                assert!((mass.volume / v - 1.0).abs() < 1e-10);
                assert!((mass.area / a - 1.0).abs() < 1e-10);
                let mesh = tessellate(&body, &FacetOptions::new(scale * 0.001, 0.16)).unwrap();
                assert!(mesh.is_closed());
                assert!((mesh.volume() / v - 1.0).abs() < 0.005);
            }
            let wall = 0.1 * scale;
            let shell = hollow(&rounded, wall, &[]).unwrap();
            assert_eq!(check(&shell), []);
            let expected = properties(r, h, b).0 - properties(r - wall, h - 2.0 * wall, b - wall).0;
            assert!((mass_properties(&shell).unwrap().volume / expected - 1.0).abs() < 1e-10);
        }
    }
    // A complete tube still cannot be grown across its central hole.
    let ring = torus(&Frame::world(), 2.0, 1.0).unwrap();
    assert!(offset_body(&ring, 1.1).is_err());
}
