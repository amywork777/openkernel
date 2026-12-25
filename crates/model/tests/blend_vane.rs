//! Rounds along the foot of a wall with half-round ends, standing on a
//! spherical crown.
//!
//! The foot is a closed chain of four smooth edges. The two at the ends are
//! half circles seen from above, so each leaves and arrives square to the
//! line between its ends: sections of the round cannot be taken on parallel
//! planes along that line, and have to be taken square to the edge.

use openkernel_geom::{Curve, KnotVector, NurbsDirection, NurbsSurface, Surface};
use openkernel_math::{Frame, Interval, Point3, Transform, Vec3};
use openkernel_model::{
    arrange_sheets, blend_edges, block, copy_under, cylinder, extract_sheet, mass_properties,
    sew_sheets, surface_sheet, tessellate, unite, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId, FaceId};
use std::f64::consts::PI;

/// The radius of the crown's sphere, of its rim, and the rim's height.
const SPHERE: f64 = 800.0;
const RIM: f64 = 100.0;
const EDGE: f64 = 3.0;

fn sizes(body: &Body) -> (f64, f64) {
    let held = mass_properties(body).unwrap();
    (held.volume, held.area)
}

fn faces(body: &Body, keep: impl Fn(&Surface) -> bool) -> Vec<FaceId> {
    (body.faces())
        .filter(|&f| {
            (body.surface(body.face(f).surface.unwrap()).def.as_basic()).is_some_and(&keep)
        })
        .collect()
}

fn pieces(sheet: &Body) -> Vec<Body> {
    (sheet.faces())
        .map(|f| extract_sheet(sheet, &[f]).unwrap())
        .collect()
}

/// A disc of radius 100 whose top is a sphere of radius 800, three high at
/// the rim. With `exact` the top is the sphere written as one rational
/// biquadratic patch (the stereographic chart); without, the plain
/// biquadratic patch on the same control points, a dome a little lower.
fn crown(exact: bool) -> Body {
    let middle = EDGE - RIM * 63f64.sqrt();
    let h = 0.09;
    let chart = [(-h, h * h), (0., -h * h), (h, h * h)];
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for (u, uu) in chart {
        for (v, vv) in chart {
            let w = 1. + uu + vv;
            points.push(Point3::new(
                2. * SPHERE * u / w,
                2. * SPHERE * v / w,
                middle + SPHERE * (1. - uu - vv) / w,
            ));
            weights.push(w);
        }
    }
    let way = || NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let top = NurbsSurface::new(way(), way(), points, exact.then_some(weights)).unwrap();
    let unit = Interval::new(0., 1.);
    let top = surface_sheet(&top.into(), unit, unit).unwrap();
    let rim = cylinder(&Frame::world(), RIM, 2. * EDGE).unwrap();
    let wall = extract_sheet(&rim, &faces(&rim, |s| matches!(s, Surface::Cylinder(_)))).unwrap();
    let floor = extract_sheet(
        &rim,
        &faces(
            &rim,
            |s| matches!(s, Surface::Plane(p) if p.point.z.abs() < 1e-7),
        ),
    )
    .unwrap();
    let cut = arrange_sheets(&[&top, &wall]).unwrap();
    assert_eq!(cut.len(), 2);
    let least = |parts: Vec<Body>, size: fn(&Body) -> f64| {
        (parts.into_iter())
            .min_by(|a, b| size(a).total_cmp(&size(b)))
            .unwrap()
    };
    // The patch inside the rim, and the rim under the patch.
    let cap = least(pieces(&cut[0]), |p| mass_properties(p).unwrap().area);
    let wall = least(pieces(&cut[1]), |p| mass_properties(p).unwrap().centre.z);
    let body = sew_sheets(&[&cap, &wall, &floor]).unwrap();
    assert_eq!(check(&body), vec![]);
    assert_eq!(body.faces().count(), 3);
    body
}

/// A wall on the crown along the x axis from `x0` to `x1`, `2 half` thick
/// with half-round ends, and the edges round its foot.
fn vane(crown: &Body, x0: f64, x1: f64, half: f64) -> (Body, Vec<EdgeId>) {
    let top = 30.;
    let at = |body: Body, x: f64, y: f64| {
        copy_under(&body, &Transform::translation(Vec3::new(x, y, 1.)))
    };
    let length = x1 - x0;
    let middle = Frame::at(Point3::new(length / 2., half, 0.));
    let slab = at(block(&middle, length, 2. * half, top).unwrap(), x0, -half);
    let end = |x: f64| at(cylinder(&Frame::world(), half, top).unwrap(), x, 0.);
    let plan = unite(&unite(&slab, &end(x0)).unwrap(), &end(x1)).unwrap();
    let body = unite(crown, &plan).unwrap();
    assert_eq!(check(&body), vec![]);
    let near = |p: Point3| {
        p.x > x0 - half - 1.
            && p.x < x1 + half + 1.
            && p.y.abs() < half + 0.1
            && p.z > EDGE
            && p.z < 10.
    };
    let foot: Vec<EdgeId> = (body.edges())
        .filter(|&e| {
            body.edge_ends(e)
                .is_some_and(|ends| ends.iter().all(|&v| near(body.position(v))))
                && !matches!(body.edge_curve(e), Some((Curve::Line(_), _)))
        })
        .collect();
    assert_eq!(foot.len(), 4);
    (body, foot)
}

fn sound(body: &Body) {
    assert_eq!(check(body), vec![]);
    // The crown's three faces, the wall's five, and four of the round.
    assert_eq!(body.faces().count(), 12);
    assert!(tessellate(body, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

/// The round fills the corner between the wall and the crown. The wall
/// stands within seven degrees of square to the crown all the way round, so
/// a section of the fill is between 0.16 and 0.28 of r squared (it is
/// 1 − π/4 at a right angle), and the fill is as long as the foot at the
/// least and as the path of the ball's centre, on the slope, at the most.
fn filled(r: f64, length: f64, half: f64) -> [f64; 2] {
    let foot = 2. * length + 2. * PI * half;
    [
        0.16 * r * r * foot,
        0.28 * r * r * (foot + 2. * PI * r) * 1.01,
    ]
}

/// brep-bench's `fillet/vane-on-a-spherical-crown`: the statement, and the
/// volume and area it gives for the result.
#[test]
fn a_vane_on_a_spherical_crown() {
    let (body, foot) = vane(&crown(true), 22., 88., 2.);
    let round = blend_edges(&body, &foot, 2.).unwrap();
    sound(&round);
    let (volume, area) = sizes(&round);
    assert!((volume - 199664.875954).abs() < 1e-5, "{volume}");
    assert!((area - 68173.01773885).abs() < 1e-6, "{area}");
}

#[test]
fn a_vane_at_several_radii() {
    let (body, foot) = vane(&crown(true), 22., 88., 2.);
    let (whole, _) = sizes(&body);
    for r in [0.1, 0.5, 1., 2.] {
        let round = blend_edges(&body, &foot, r).unwrap_or_else(|e| panic!("radius {r}: {e}"));
        sound(&round);
        let [least, most] = filled(r, 66., 2.);
        let fill = sizes(&round).0 - whole;
        assert!(
            fill > least && fill < most,
            "{r}: {fill} in {least}..{most}"
        );
    }
}

#[test]
fn a_vane_wherever_it_stands() {
    for exact in [true, false] {
        let crown = crown(exact);
        for (x0, x1, half) in [
            (-33., 33., 2.),
            (-88., -22., 2.),
            (40., 60., 2.),
            (22., 88., 5.),
            (-20., 70., 3.),
        ] {
            let (body, foot) = vane(&crown, x0, x1, half);
            let (whole, _) = sizes(&body);
            for r in [0.5, 2.] {
                let round = blend_edges(&body, &foot, r)
                    .unwrap_or_else(|e| panic!("{exact} {x0}..{x1} by {half}, radius {r}: {e}"));
                sound(&round);
                let [least, most] = filled(r, x1 - x0, half);
                let fill = sizes(&round).0 - whole;
                assert!(
                    fill > least && fill < most,
                    "{exact} {x0}..{x1} by {half}, {r}: {fill} in {least}..{most}"
                );
            }
        }
    }
}
