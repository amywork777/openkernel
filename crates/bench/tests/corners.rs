//! Constant-radius straight fillet sections, including non-right angles.
use openkernel_corpus::{rounded, turned};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, mass_properties, subtract, unite, Profile,
    ProfileSide::{Arc, Line},
};
use openkernel_topo::{check, compare, Body, EdgeId};
use std::f64::consts::PI;

fn verify(result: Body, area: f64, volume: f64) {
    assert!(check(&result).is_empty());
    let xt = openkernel_xt::write_text(&[&result], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(&result, &copy).unwrap();
    let text = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
    let parts = openkernel_step::read_text(&text).unwrap();
    assert_eq!(parts.len(), 1);
    for b in [&result, &copy, &parts[0]] {
        let m = mass_properties(b).unwrap();
        assert!((m.area - area).abs() < 1e-8, "area {area} got {}", m.area);
        assert!(
            (m.volume - volume).abs() < 1e-8,
            "volume {volume} got {}",
            m.volume
        );
    }
}
fn direction(angle: f64) -> Vec3 {
    Vec3::new(angle.cos(), angle.sin(), 0.)
}
fn wedge(angle: f64, r: f64, low: f64, high: f64) -> Body {
    let t = r / (angle * 0.5).tan();
    let p = Vec3::Z * low;
    let profile = Profile::new(
        p,
        Vec3::Z,
        &[
            Line {
                to: p + t * Vec3::X,
            },
            Arc {
                to: p + t * direction(angle),
                centre: p + t * Vec3::X + r * Vec3::Y,
                anticlockwise: false,
            },
            Line { to: p },
        ],
    )
    .unwrap();
    extrude(&profile, Vec3::Z * (high - low)).unwrap()
}

#[test]
fn acute_and_obtuse_exterior_corners() {
    for degrees in [45_f64, 60., 90., 120., 150.] {
        let a = degrees.to_radians();
        let profile =
            Profile::polygon(Vec3::Z, &[Vec3::ZERO, 4. * Vec3::X, 4. * direction(a)]).unwrap();
        let b = extrude(&profile, Vec3::Z * 3.).unwrap();
        let r = 0.25;
        let t = r / (a * 0.5).tan();
        // Two tangent triangles less the sector between the radii.
        let cut = r * t - 0.5 * r * r * (PI - a);
        let area = 8. * a.sin();
        let perimeter = 8. + 8. * (a / 2.).sin();
        let change = r * (PI - a) - 2. * t;
        verify(
            blend_edges(&b, &[corner(&b)], r).unwrap(),
            2. * area + 3. * perimeter - 2. * cut + 3. * change,
            3. * (area - cut),
        );
        for (lo, hi, delta, h) in [(-1., 4., -2., 3.), (0.5, 2.5, 2., 2.), (1., 4., 0., 2.)] {
            let tool = wedge(a, r, lo, hi);
            let result = subtract(&b, &tool)
                .unwrap_or_else(|e| panic!("angle {degrees} low {lo} high {hi} {e}"));
            verify(
                result,
                2. * area + 3. * perimeter + delta * cut + h * change,
                3. * area - h * cut,
            );
        }
    }
}

#[test]
fn concave_corner_adds_material() {
    let x = Vec3::X * 2.;
    let y = Vec3::Y * 2.;
    let profile = Profile::polygon(Vec3::Z, &[-x - y, x - y, x, Vec3::ZERO, y, y - x]).unwrap();
    let b = extrude(&profile, Vec3::Z * 3.).unwrap();
    let r = 0.25;
    let added = r * r * (1. - PI / 4.);
    let tool = wedge(PI / 2., r, 0., 3.);
    for result in [
        unite(&b, &tool).unwrap(),
        blend_edges(&b, &[corner(&b)], r).unwrap(),
    ] {
        verify(
            result,
            24. + 2. * added + 3. * (16. + r * (PI / 2. - 2.)),
            36. + 3. * added,
        );
    }
}

fn corner(b: &Body) -> EdgeId {
    b.edges()
        .find(|&e| {
            b.edge_ends(e).is_some_and(|ends| {
                ends.iter().all(|&v| {
                    let p = b.position(v);
                    p.x.hypot(p.y) < 1e-10
                })
            })
        })
        .unwrap()
}
fn rim(b: &Body, r: f64, z: f64) -> EdgeId {
    b.edges()
        .find(|&e| {
            let p = b.edge_curve(e).unwrap().0.point(0.);
            (p.z - z).abs() < 1e-10 && (p.x.hypot(p.y) - r).abs() < 1e-10
        })
        .unwrap()
}
#[test]
fn circular_rims_cut_and_fill() {
    let b = cylinder(&Frame::world(), 3., 4.).unwrap();
    let e = rim(&b, 3., 4.);
    let expected = turned::rounded_rim();
    verify(
        blend_edges(&b, &[e], 1.).unwrap(),
        expected.area,
        expected.volume,
    );
    let b = unite(
        &cylinder(&Frame::world(), 5., 2.).unwrap(),
        &cylinder(&Frame::at(Vec3::Z), 2., 5.).unwrap(),
    )
    .unwrap();
    let expected = turned::filleted_boss();
    verify(
        blend_edges(&b, &[rim(&b, 2., 2.)], 1.).unwrap(),
        expected.area,
        expected.volume,
    );
}

#[test]
fn all_box_edges_in_either_order() {
    let b = block(&Frame::world(), 6., 8., 10.).unwrap();
    let mut edges: Vec<_> = b.edges().collect();
    let expected = rounded::rounded_box();
    for _ in 0..2 {
        verify(
            blend_edges(&b, &edges, 1.).unwrap(),
            expected.area,
            expected.volume,
        );
        edges.reverse();
    }
}

/// The unrounded meridian falls three units in radius over four
/// units of height. Its outward normal is (4/5, 3/5) in (r,z).
#[test]
fn both_frustum_rims_in_either_taper_direction() {
    let radius = 0.5;
    let angle = 0.6_f64.asin();
    // Integrals of 2πρ ds and πρ² dz over ρ=c+r cos(t), z=z0+r sin(t).
    let primitive = |c: f64, t: f64| {
        let (s, k) = t.sin_cos();
        let r = radius;
        (
            2. * PI * r * (c * t + r * s),
            PI * r * (c * c * s + c * r * (t + s * k) + r * r * (s - s * s * s / 3.)),
        )
    };
    let (mut area, mut volume) = (0., 0.);
    for (c, start, end) in [(4., -PI / 2., angle), (1.75, angle, PI / 2.)] {
        let (a0, v0) = primitive(c, start);
        let (a1, v1) = primitive(c, end);
        area += PI * c * c + a1 - a0;
        volume += v1 - v0;
    }
    // The remaining straight section spans z = 0.8 to 3.8.
    let (lo, hi) = (4.4, 2.15);
    area += PI * (lo + hi) * 3.75;
    volume += PI * (lo * lo + lo * hi + hi * hi);
    for (base, top) in [(5., 2.), (2., 5.)] {
        let b = openkernel_model::cone(&Frame::world(), base, top, 4.).unwrap();
        let edges: Vec<_> = b.edges().collect();
        let rounded = blend_edges(&b, &edges, radius).unwrap();
        assert_eq!(rounded.census().faces, 5);
        verify(rounded, area, volume);
    }
}
