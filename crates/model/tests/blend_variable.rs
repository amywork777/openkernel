use openkernel_geom::{Curve, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, blend_variable, block, extrude, mass_properties, tessellate, BlendError, Profile,
};
use openkernel_topo::{check, Body, EdgeId};

fn vertical(body: &Body, x: f64, y: f64) -> EdgeId {
    body.edges()
        .find(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                ends.iter().all(|&v| {
                    let p = body.position(v);
                    (p.x - x).abs() < 1e-10 && (p.y - y).abs() < 1e-10
                })
            })
        })
        .unwrap()
}

// A right triangle less an elliptical segment, integrated over height.
// The endpoints of the arc lie one radius from the corner on each wall.
fn removed([a, b]: [f64; 2], height: f64) -> f64 {
    let k2 = ((b - a) / height).powi(2);
    let angle = k2.acos();
    let scale = (1. + k2).sqrt() / (1. - k2).powf(1.5);
    let area = (1. - scale * (angle - angle.sin())) / 2.;
    height * area * (a * a + a * b + b * b) / 3.
}

#[test]
fn rolling_radius_increases_or_decreases_along_a_block() {
    let body = block(&Frame::world(), 4., 6., 5.).unwrap();
    let edge = vertical(&body, 2., 3.);
    for radii in [[0.2, 1.2], [1.2, 0.2], [0.5, 0.75]] {
        let rounded = blend_variable(&body, edge, radii).unwrap();
        assert_eq!(check(&rounded), []);
        assert!(tessellate(&rounded, &Default::default())
            .unwrap()
            .is_closed());
        let volume = mass_properties(&rounded).unwrap().volume;
        assert!(
            (120. - volume - removed(radii, 5.)).abs() < 1e-8,
            "{volume}"
        );
        let cone = rounded
            .faces()
            .find_map(
                |f| match rounded.surface(rounded.face(f).surface?).def.as_basic()? {
                    Surface::Cone(c) => Some(c),
                    _ => None,
                },
            )
            .unwrap();
        let [p, q] = body.edge_ends(edge).unwrap().map(|v| body.position(v));
        let surface = Surface::Cone(*cone);
        for i in 0..=20 {
            let t = i as f64 / 20.;
            let r = radii[0] + (radii[1] - radii[0]) * t;
            let centre = p.lerp(q, t) - (Vec3::X + Vec3::Y) * r;
            for n in [Vec3::X, Vec3::Y] {
                let contact = centre + n * r;
                assert!(surface.signed_distance(contact).abs() < 1e-10);
                assert!(surface.normal_near(contact).unwrap().distance(n) < 1e-10);
            }
        }
        assert_eq!(
            rounded
                .edges()
                .filter(|&e| matches!(rounded.edge_curve(e), Some((Curve::Ellipse(_), _))))
                .count(),
            2
        );
    }
}

#[test]
fn concave_radius_fills_a_reentrant_corner() {
    let points = [(0., 0.), (5., 0.), (5., 2.), (2., 2.), (2., 5.), (0., 5.)]
        .map(|(x, y)| Vec3::new(x, y, 0.));
    let angle = extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 4.).unwrap();
    let edge = vertical(&angle, 2., 2.);
    let radii = [0.3, 0.9];
    let rounded = blend_variable(&angle, edge, radii).unwrap();
    assert_eq!(check(&rounded), []);
    assert!((mass_properties(&rounded).unwrap().volume - 64. - removed(radii, 4.)).abs() < 1e-8);
    assert!(tessellate(&rounded, &Default::default())
        .unwrap()
        .is_closed());
}

#[test]
fn constant_limit_and_invalid_laws() {
    let body = block(&Frame::world(), 4., 6., 2.).unwrap();
    let edge = vertical(&body, 2., 3.);
    for bad in [0., -1., f64::NAN, f64::INFINITY] {
        assert_eq!(
            blend_variable(&body, edge, [0.1, bad]).unwrap_err(),
            BlendError::BadRadius
        );
    }
    assert!(blend_variable(&body, edge, [0.1, 2.2]).is_err());
    let a = blend_variable(&body, edge, [0.4; 2]).unwrap();
    let b = blend_edges(&body, &[edge], 0.4).unwrap();
    openkernel_topo::compare(&a, &b).unwrap();
}
