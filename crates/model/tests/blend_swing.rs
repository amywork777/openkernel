//! Rounds that swing about an edge left sharp.
//!
//! Round every edge of an L-shaped prism but its inside one, and at each end
//! of that edge two rounds meet a sharp edge standing square to the face
//! they share. The ball swings about the edge's line there, and the solid
//! is every point a ball of that radius lying inside the prism reaches.

use openkernel_geom::Surface;
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, block, cylinder, extrude, mass_properties, subtract, tessellate, BlendError,
    FacetOptions, Profile,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

const L: [(f64, f64); 6] = [(0., 0.), (9., 0.), (9., 3.), (3., 3.), (3., 7.), (0., 7.)];

/// The prism `height` high on a polygon in the plane z = 0.
fn prism(outline: &[(f64, f64)], height: f64) -> Body {
    let points: Vec<Point3> = outline
        .iter()
        .map(|&(x, y)| Point3::new(x, y, 0.0))
        .collect();
    extrude(
        &Profile::polygon(Vec3::Z, &points).unwrap(),
        Vec3::Z * height,
    )
    .unwrap()
}

/// Every edge but the upright ones through the given corners.
fn all_but_uprights(body: &Body, corners: &[(f64, f64)]) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            !((a.z - b.z).abs() > 1e-9
                && corners
                    .iter()
                    .any(|&(x, y)| (a.x - x).hypot(a.y - y) < 1e-9))
        })
        .collect()
}

fn tori(body: &Body) -> Vec<(f64, f64)> {
    (body.faces())
        .filter_map(|f| {
            let surface = body.surface(body.face(f).surface.unwrap());
            match surface.def.as_basic() {
                Some(Surface::Torus(t)) => Some((t.major_radius, t.minor_radius)),
                _ => None,
            }
        })
        .collect()
}

fn assert_mass(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = mass_properties(body).unwrap();
    assert!(
        (found.volume - volume).abs() <= 1e-9 * volume,
        "{name}: volume {}, expected {volume}",
        found.volume
    );
    assert!(
        (found.area - area).abs() <= 1e-9 * area,
        "{name}: area {}, expected {area}",
        found.area
    );
    let mesh = tessellate(body, &FacetOptions::new(0.01, 0.1)).unwrap();
    assert!(mesh.is_closed(), "{name}: mesh is open");
}

#[test]
fn an_l_prism_with_its_inside_edge_left_sharp() {
    // brep-bench fillet/l-prism-convex-edges: the hexagon's prism 5 high,
    // every edge rounded to radius 1 but the upright one at (3, 3). The
    // solid is the prism shrunk by 1 and grown by 1 (Steiner), its plan the
    // hexagon shrunk by 1 with its inside corner rounded to radius 1.
    let body = prism(&L, 5.0);
    let edges = all_but_uprights(&body, &[(3.0, 3.0)]);
    assert_eq!(edges.len(), 17);
    let rounded = blend_edges(&body, &edges, 1.0).unwrap();
    assert_eq!(tori(&rounded), [(1.0, 1.0), (1.0, 1.0)]);
    assert_mass(
        "L-prism",
        &rounded,
        126.0 + 187.0 * PI / 12.0 + PI * PI / 4.0,
        90.0 + 33.0 * PI + PI * PI / 2.0,
    );
}

/// The level edges of `body` that end at `corner`.
fn level_edges_at(body: &Body, corner: Point3) -> Vec<EdgeId> {
    let near = 1e-9 * (1.0 + corner.norm());
    (body.edges())
        .filter(|&e| {
            let Some([a, b]) = body.edge_ends(e).map(|ends| ends.map(|v| body.position(v))) else {
                return false;
            };
            (a.z - b.z).abs() <= near && (a.distance(corner) <= near || b.distance(corner) <= near)
        })
        .collect()
}

/// What two rounds of radius `r` along edges of lengths `lengths`, each
/// running out square at its far end, and the swing through `angle` between
/// them take from the volume, and the change they make to the area.
fn two_rounds(r: f64, lengths: [f64; 2], angle: f64) -> (f64, f64) {
    let run = lengths[0] + lengths[1];
    let spandrel = (1.0 - PI / 4.0) * r * r;
    // The swing: the spandrel turned about the sharp edge, its centroid
    // (5/6 − π/4) r³ / spandrel from the edge. Its torus has area
    // (π/2 − 1) r² a radian, in place of half r² a radian of the flat face.
    let volume = spandrel * run + angle * r.powi(3) * (5.0 / 6.0 - PI / 4.0);
    let area = (PI / 2.0 - 2.0) * r * run + angle * r * r * (PI / 2.0 - 1.5) - 2.0 * spandrel;
    (volume, area)
}

#[test]
fn only_the_two_edges_at_the_inside_corner() {
    let body = prism(&L, 5.0);
    let before = mass_properties(&body).unwrap();
    let edges = level_edges_at(&body, Point3::new(3.0, 3.0, 5.0));
    assert_eq!(edges.len(), 2);
    let rounded = blend_edges(&body, &edges, 1.0).unwrap();
    assert_eq!(tori(&rounded), [(1.0, 1.0)]);
    let (volume, area) = two_rounds(1.0, [6.0, 4.0], PI / 2.0);
    assert_mass(
        "two edges",
        &rounded,
        before.volume - volume,
        before.area + area,
    );
}

#[test]
fn a_corner_that_is_not_square_in_plan() {
    // The inside corner at (4, 3) turns through 45 degrees, and the far
    // ends of its two edges are square.
    let plan = [
        (0., 0.),
        (10., 0.),
        (10., 3.),
        (4., 3.),
        (1., 6.),
        (-0.5, 4.5),
    ];
    let body = prism(&plan, 4.0);
    let before = mass_properties(&body).unwrap();
    let edges = level_edges_at(&body, Point3::new(4.0, 3.0, 4.0));
    assert_eq!(edges.len(), 2);
    let r = 0.5;
    let rounded = blend_edges(&body, &edges, r).unwrap();
    assert_eq!(tori(&rounded), [(r, r)]);
    let (volume, area) = two_rounds(r, [6.0, 18f64.sqrt()], PI / 4.0);
    assert_mass(
        "45 degree swing",
        &rounded,
        before.volume - volume,
        before.area + area,
    );
}

#[test]
fn the_floor_of_a_pocket_round_a_corner_that_sticks_into_it() {
    // An L-shaped pocket 5 deep in a block: the pocket's floor meets its
    // walls in concave edges, and at the L's inside corner two of them meet
    // the sharp convex edge of the block's corner sticking into the pocket.
    // The ball rolls in the pocket and swings about that edge.
    let slab = block(&Frame::at(Point3::new(4.0, 3.0, 0.0)), 14.0, 12.0, 8.0).unwrap();
    let mut pocket = prism(&L, 5.0);
    pocket.transform(&Transform::translation(Vec3::Z * 3.0));
    let body = subtract(&slab, &pocket).unwrap();
    let before = mass_properties(&body).unwrap();
    let edges = level_edges_at(&body, Point3::new(3.0, 3.0, 3.0));
    assert_eq!(edges.len(), 2);
    let rounded = blend_edges(&body, &edges, 1.0).unwrap();
    assert_eq!(tori(&rounded), [(1.0, 1.0)]);
    let (volume, area) = two_rounds(1.0, [6.0, 4.0], PI / 2.0);
    assert_mass(
        "pocket floor",
        &rounded,
        before.volume + volume,
        before.area + area,
    );
}

#[test]
fn any_size() {
    // Sizes whose coordinates are not round numbers in binary: the rounds'
    // ends are cut like any other and the corner joined up without cutting.
    for scale in [0.004, 0.37, 1.0, 25.4] {
        let body = prism(&L.map(|(x, y)| (x * scale, y * scale)), 5.0 * scale);
        let edges = all_but_uprights(&body, &[(3.0 * scale, 3.0 * scale)]);
        let rounded = blend_edges(&body, &edges, scale).unwrap();
        assert_eq!(tori(&rounded).len(), 2, "scale {scale}");
        assert_mass(
            &format!("scale {scale}"),
            &rounded,
            (126.0 + 187.0 * PI / 12.0 + PI * PI / 4.0) * scale.powi(3),
            (90.0 + 33.0 * PI + PI * PI / 2.0) * scale.powi(2),
        );
    }
}

#[test]
fn any_way_up() {
    // The two edges at the inside corner alone: with every edge rounded the
    // ordinary corners of a turned prism are often refused, which is not
    // this corner's doing.
    let turn = Transform::rotation(Point3::new(0.3, -1.1, 0.7), Vec3::new(1.0, -2.0, 0.5), 0.83)
        .unwrap()
        .then(&Transform::translation(Vec3::new(-17.0, 4.5, 9.25)));
    for scale in [0.004, 1.0, 25.4] {
        let mut body = prism(&L.map(|(x, y)| (x * scale, y * scale)), 5.0 * scale);
        let before = mass_properties(&body).unwrap();
        let corner = Point3::new(3.0 * scale, 3.0 * scale, 5.0 * scale);
        let edges = level_edges_at(&body, corner);
        assert_eq!(edges.len(), 2);
        // Entities keep their names through a rigid motion.
        body.transform(&turn);
        let rounded = blend_edges(&body, &edges, scale).unwrap();
        assert_eq!(tori(&rounded), [(scale, scale)], "scale {scale}");
        let (volume, area) = two_rounds(scale, [6.0 * scale, 4.0 * scale], PI / 2.0);
        assert_mass(
            &format!("turned, scale {scale}"),
            &rounded,
            before.volume - volume,
            before.area + area,
        );
    }
}

#[test]
fn a_hole_drilled_after_the_rounds() {
    // The rounded solid is one to go on working with.
    let body = prism(&L, 5.0);
    let edges = all_but_uprights(&body, &[(3.0, 3.0)]);
    let rounded = blend_edges(&body, &edges, 1.0).unwrap();
    let drill = cylinder(&Frame::at(Point3::new(6.0, 1.5, -1.0)), 0.5, 7.0).unwrap();
    let drilled = subtract(&rounded, &drill).unwrap();
    assert_eq!(tori(&drilled).len(), 2);
    assert_mass(
        "drilled",
        &drilled,
        126.0 + 187.0 * PI / 12.0 + PI * PI / 4.0 - PI * 0.25 * 5.0,
        90.0 + 33.0 * PI + PI * PI / 2.0 - 2.0 * PI * 0.25 + PI * 5.0,
    );
}

#[test]
fn nothing_else_may_stand_where_the_ball_swings() {
    // A hole 0.6 from the inside corner is within the ball's reach of it.
    let body = prism(&L, 5.0);
    let drill = cylinder(&Frame::at(Point3::new(2.4, 2.4, -1.0)), 0.2, 7.0).unwrap();
    let drilled = subtract(&body, &drill).unwrap();
    let edges = level_edges_at(&drilled, Point3::new(3.0, 3.0, 5.0));
    assert_eq!(edges.len(), 2);
    assert!(matches!(
        blend_edges(&drilled, &edges, 1.0),
        Err(BlendError::TooLarge(_))
    ));
    // The same hole clear of the ball is no trouble.
    let drill = cylinder(&Frame::at(Point3::new(1.5, 1.5, -1.0)), 0.2, 7.0).unwrap();
    let drilled = subtract(&body, &drill).unwrap();
    let before = mass_properties(&drilled).unwrap();
    let edges = level_edges_at(&drilled, Point3::new(3.0, 3.0, 5.0));
    let rounded = blend_edges(&drilled, &edges, 1.0).unwrap();
    let (volume, area) = two_rounds(1.0, [6.0, 4.0], PI / 2.0);
    assert_mass(
        "hole clear of the ball",
        &rounded,
        before.volume - volume,
        before.area + area,
    );
}

#[test]
fn a_sharp_edge_shorter_than_the_radius_is_refused() {
    let body = prism(&L, 0.8);
    let edges = level_edges_at(&body, Point3::new(3.0, 3.0, 0.8));
    assert_eq!(edges.len(), 2);
    assert!(matches!(
        blend_edges(&body, &edges, 1.0),
        Err(BlendError::TooLarge(_))
    ));
}

#[test]
fn rounds_about_a_leaning_edge_still_stop_flat() {
    // Sheared, the sharp edge leans from the face the rounds share, and the
    // ball's centre would go round an ellipse: not done, and as before.
    let points: Vec<Point3> = L.iter().map(|&(x, y)| Point3::new(x, y, 0.0)).collect();
    let profile = Profile::polygon(Vec3::Z, &points).unwrap();
    let body = extrude(&profile, Vec3::new(1.0, 0.5, 5.0)).unwrap();
    let edges = level_edges_at(&body, Point3::new(4.0, 3.5, 5.0));
    assert_eq!(edges.len(), 2);
    if let Ok(rounded) = blend_edges(&body, &edges, 1.0) {
        assert_eq!(check(&rounded), []);
        assert_eq!(tori(&rounded), []);
    }
}
