//! Rounds that end on stops leaning against the edge, beside spline walls.
//!
//! A ball that rolls up to a stop which is not square to the edge rests,
//! at the last, on a wall past the corner where the wall's face ends. A
//! spline wall is held only as far as its border, which is often exactly
//! that corner, so the ball has to be placed on the wall carried on.

use openkernel_geom::{KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, Plane};
use openkernel_math::{Interval, Point3, Vec3};
use openkernel_model::{
    blend_edges, mass_properties, sew_sheets, surface_sheet, tessellate, trim_sheet_wires,
    FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

const SIDE: f64 = 20.0;

fn bezier(points: &[(f64, f64)]) -> NurbsCurve {
    let degree = points.len() - 1;
    NurbsCurve::new(
        degree,
        KnotVector::bezier(degree, 0., 1.).unwrap(),
        points.iter().map(|&(u, v)| Point3::new(u, v, 0.)).collect(),
        None,
    )
    .unwrap()
}

/// The block on the square of side 20 in the xy plane, upright sides, under
/// the bicubic Bézier patch with control heights `h[i][j]` over
/// `(20i/3, 20j/3)`.
fn under(h: [[f64; 4]; 4]) -> Body {
    let third = SIDE / 3.;
    let way = || NurbsDirection {
        degree: 3,
        knots: KnotVector::bezier(3, 0., 1.).unwrap(),
        count: 4,
    };
    let mut points = Vec::new();
    for (i, row) in h.iter().enumerate() {
        for (j, &z) in row.iter().enumerate() {
            points.push(Point3::new(third * i as f64, third * j as f64, z));
        }
    }
    let top = NurbsSurface::new(way(), way(), points, None).unwrap();
    let unit = Interval::new(0., 1.);
    let top = surface_sheet(&top.into(), unit, unit).unwrap();
    let span = Interval::new(0., SIDE);
    let floor = Plane::new(Point3::new(0., 0., 0.), Vec3::Z, Vec3::X).unwrap();
    let mut floor = surface_sheet(&floor.into(), span, span).unwrap();
    floor.reverse_orientation();
    let side = |start: Point3, along: Vec3, heights: [f64; 4]| {
        let out = Vec3::new(along.y, -along.x, 0.);
        let wall = Plane::new(start, out, along).unwrap();
        let wall = surface_sheet(&wall.into(), span, span).unwrap();
        let wire = vec![
            bezier(&[(0., 0.), (SIDE, 0.)]),
            bezier(&[(SIDE, 0.), (SIDE, heights[3])]),
            bezier(&[
                (SIDE, heights[3]),
                (2. * third, heights[2]),
                (third, heights[1]),
                (0., heights[0]),
            ]),
            bezier(&[(0., heights[0]), (0., 0.)]),
        ];
        trim_sheet_wires(&wall, &[wire]).unwrap()
    };
    let sides = [
        side(
            Point3::new(0., 0., 0.),
            Vec3::X,
            [h[0][0], h[1][0], h[2][0], h[3][0]],
        ),
        side(Point3::new(SIDE, 0., 0.), Vec3::Y, h[3]),
        side(
            Point3::new(SIDE, SIDE, 0.),
            -Vec3::X,
            [h[3][3], h[2][3], h[1][3], h[0][3]],
        ),
        side(
            Point3::new(0., SIDE, 0.),
            -Vec3::Y,
            [h[0][3], h[0][2], h[0][1], h[0][0]],
        ),
    ];
    let body = sew_sheets(&[&top, &floor, &sides[0], &sides[1], &sides[2], &sides[3]]).unwrap();
    assert!(check(&body).is_empty());
    assert_eq!(body.faces().count(), 6);
    body
}

/// The top edge over the side y = 0, or over the side x = 0.
fn top_edge(body: &Body, over_y: bool) -> Vec<EdgeId> {
    let found: Vec<EdgeId> = (body.edges())
        .filter(|&e| {
            body.edge_ends(e).is_some_and(|ends| {
                let [a, b] = ends.map(|v| body.position(v));
                let (off, along) = if over_y {
                    (a.y.abs() + b.y.abs(), (a.x - b.x).abs())
                } else {
                    (a.x.abs() + b.x.abs(), (a.y - b.y).abs())
                };
                off < 1e-9 && along > 1. && a.z > 1. && b.z > 1.
            })
        })
        .collect();
    assert_eq!(found.len(), 1);
    found
}

fn sizes(body: &Body) -> (f64, f64) {
    let held = mass_properties(body).unwrap();
    (held.volume, held.area)
}

fn sound(body: &Body) {
    assert_eq!(check(body), vec![]);
    assert_eq!(body.faces().count(), 7);
    assert!(tessellate(body, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

/// A flat top `z = base + across_x x + across_y y` written as the patch.
fn flat(base: f64, slope_x: f64, slope_y: f64) -> [[f64; 4]; 4] {
    let third = SIDE / 3.;
    let mut h = [[0.; 4]; 4];
    for (i, row) in h.iter_mut().enumerate() {
        for (j, z) in row.iter_mut().enumerate() {
            *z = base + slope_x * third * i as f64 + slope_y * third * j as f64;
        }
    }
    h
}

/// A flat top that slopes along the edge makes the sides at the edge's
/// ends lean against it. The round is then a cylinder cut by two parallel
/// planes, and everything about it is known: a prism of the corner's
/// section, as long as the edge.
#[test]
fn a_flat_spline_top_sloping_along_the_edge() {
    for (base, along, across, r) in [
        (6., 0., 0.2, 1.),
        (6., 0.1, 0.2, 1.),
        (12., -0.25, 0.15, 1.5),
        (4., 0.6, 0.1, 0.8),
        (16., -0.5, -0.1, 2.),
        (8., 0.02, -0.3, 0.25),
        (5., 0.3, 0., 3.),
    ] {
        let body = under(flat(base, along, across));
        let said = format!("base {base} along {along} across {across} radius {r}");
        let round =
            blend_edges(&body, &top_edge(&body, true), r).unwrap_or_else(|e| panic!("{said}: {e}"));
        sound(&round);
        // The angle inside the edge, between the side and the top.
        let inside = PI - (across / (1. + along * along + across * across).sqrt()).acos();
        let reach = r / (0.5 * inside).tan();
        let corner = r * r * (1. / (0.5 * inside).tan() - 0.5 * (PI - inside));
        let length = SIDE * (1. + along * along).sqrt();
        let whole = SIDE * SIDE * (base + 0.5 * SIDE * (along + across));
        let skin = SIDE * SIDE * (1. + (1. + along * along + across * across).sqrt())
            + SIDE * (base + 0.5 * SIDE * along)
            + SIDE * (base + 0.5 * SIDE * along + SIDE * across)
            + SIDE * (base + 0.5 * SIDE * across)
            + SIDE * (base + SIDE * along + 0.5 * SIDE * across);
        let volume = whole - corner * length;
        let area = skin - 2. * reach * length + r * (PI - inside) * length
            - 2. * corner * (1. + along * along).sqrt();
        let (got_volume, got_area) = sizes(&round);
        assert!(
            (got_volume - volume).abs() < 1e-7,
            "{said}: {got_volume} for {volume}"
        );
        assert!(
            (got_area - area).abs() < 1e-7,
            "{said}: {got_area} for {area}"
        );
    }
}

const DOME: [[f64; 4]; 4] = [
    [4., 6., 7., 5.],
    [6., 14., 12., 7.],
    [5., 13., 16., 8.],
    [3., 6., 8., 6.],
];

/// The dome of brep-bench's `fillet/bezier-dome-one-edge`, whose volume
/// and area two other kernels agree on.
#[test]
fn a_dome_edge_between_leaning_sides() {
    let body = under(DOME);
    let round = blend_edges(&body, &top_edge(&body, true), 1.).unwrap();
    sound(&round);
    let (volume, area) = sizes(&round);
    assert!((volume - 3149.170713175).abs() < 1e-6, "{volume}");
    assert!((area - 1307.507498975).abs() < 1e-6, "{area}");
}

/// The same dome laid the other way about, and mirrored, is the same
/// solid: the edge then runs along the patch's other parameter, or
/// against it, and has to come out the same.
#[test]
fn a_dome_edge_whichever_way_the_patch_runs() {
    let body = under(DOME);
    let (volume, area) = sizes(&blend_edges(&body, &top_edge(&body, true), 1.).unwrap());
    let mut turned = [[0.; 4]; 4];
    let mut mirrored = [[0.; 4]; 4];
    for i in 0..4 {
        for j in 0..4 {
            turned[j][i] = DOME[i][j];
            mirrored[3 - i][j] = DOME[i][j];
        }
    }
    for (h, over_y) in [(turned, false), (mirrored, true)] {
        let body = under(h);
        let round = blend_edges(&body, &top_edge(&body, over_y), 1.).unwrap();
        sound(&round);
        let (v, a) = sizes(&round);
        assert!((v - volume).abs() < 1e-7, "{v} for {volume}");
        assert!((a - area).abs() < 1e-7, "{a} for {area}");
    }
}

/// Every top edge of the dome, one at a time and at several radii.
#[test]
fn each_dome_edge_at_several_radii() {
    let mut quarter = DOME;
    for _ in 0..4 {
        // A quarter turn of the heights brings the next edge over y = 0.
        let mut next = [[0.; 4]; 4];
        for i in 0..4 {
            for j in 0..4 {
                next[j][3 - i] = quarter[i][j];
            }
        }
        quarter = next;
        let body = under(quarter);
        let (whole, _) = sizes(&body);
        let mut last = whole;
        for r in [0.25, 0.5, 1., 1.5] {
            let round = blend_edges(&body, &top_edge(&body, true), r)
                .unwrap_or_else(|e| panic!("radius {r}: {e}"));
            sound(&round);
            let (volume, _) = sizes(&round);
            // A larger round takes more, and none takes more than the
            // square corner of its own size along the edge would.
            assert!(
                volume < last && volume > whole - 2. * r * r * SIDE,
                "{r}: {volume}"
            );
            last = volume;
        }
    }
}
