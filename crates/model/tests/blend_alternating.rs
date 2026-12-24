//! Rounds at a corner where three convex and three concave edges alternate:
//! the "teddy bear" test, three square bars leaving the corner of a cube.
//!
//! No ball touches all six faces there, so one family of edges is rolled
//! first and the other runs over it. Every claim below is checked against
//! something the blend code does not compute: a volume worked out by hand,
//! the rolling ball's own conditions on each new face, and smoothness
//! across each new edge.

use openkernel_geom::Surface;
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, blend_edges_ordered, block, extrude, mass_properties, revolve, subtract, unite,
    BlendError, MixedOrder, Profile,
};
use openkernel_topo::{check, Body, EdgeId, FaceId};
use std::f64::consts::PI;

/// A cube of side `s` at the origin corner with a bar of the same section
/// along each axis, `legs[k]` long along axis `k`.
fn teddy(s: f64, legs: [f64; 3]) -> Body {
    let h = 0.5 * s;
    let cube = block(&Frame::at(Point3::new(h, h, 0.0)), s, s, s).unwrap();
    let [lx, ly, lz] = legs;
    let x = block(&Frame::at(Point3::new(s + 0.5 * lx, h, 0.0)), lx, s, s).unwrap();
    let y = block(&Frame::at(Point3::new(h, s + 0.5 * ly, 0.0)), s, ly, s).unwrap();
    let z = block(&Frame::at(Point3::new(h, h, s)), s, s, lz).unwrap();
    let body = unite(&cube, &x).unwrap();
    let body = unite(&body, &y).unwrap();
    unite(&body, &z).unwrap()
}

/// The edges with an end at `corner`.
fn edges_at(body: &Body, corner: Point3, tol: f64) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            (body.edge(e).ends).is_some_and(|ends| {
                ends.iter()
                    .any(|&v| body.position(v).distance(corner) < tol)
            })
        })
        .collect()
}

/// What rolling a unit ball over the three rounds of the first family adds
/// between them, past the flat ends of the straight blends, for a unit
/// radius: 0.360808283638.
///
/// The region is bounded by three flat ends, each a square's corner less a
/// quarter disc; by the part of each round between its two creases and its
/// two lines of contact; by three strips; and by a triangle of the ball in
/// the middle, whose sides are sixths of great circles. Its volume is a
/// third of the flux of the position vector out through them. With the
/// rounds' axes through (1, 1, 1): the flat ends give `-3 (1 - pi/4)`; the
/// rounds `-3 (sqrt 2 + 1 + pi/4)`; the triangle, about the ball's centre
/// `K = (1 + sqrt 2)(1, 1, 1)`, gives `-K . I - (3 acos(1/3) - pi)`, where
/// `I`, the integral of the unit normal over it, is half the sum over its
/// sides of arc length times inward unit normal; and each strip gives
/// 3.2289672081, a smooth double integral over the angle of the ball's
/// centre and the arc, done by quadrature.
/// `demos/fillets/teddy_exact_volume.py` does the sum without the kernel.
const FILLED: f64 = 0.360_808_283_638;

/// What three unit rounds whose axes cross leave of the unit cube between
/// them: `1 - (3 pi/4 - sqrt 2)`, the cube less the union of three quarter
/// cylinders (Steinmetz).
fn cut() -> f64 {
    1.0 - (0.75 * PI - 2f64.sqrt())
}

/// The volume of the rounded bear, worked out by hand.
///
/// A straight blend of radius `r` changes the volume by `(1 - pi/4) r²` per
/// length. The first family runs the whole length of its edges and then
/// through the corner, where it takes or leaves `cut() r³`. The second
/// family's edges are `r` shorter by then, and it ends by taking or leaving
/// `FILLED r³`.
fn expected(s: f64, legs: [f64; 3], r: f64, order: MixedOrder) -> f64 {
    let plain = s * s * (s + legs.iter().sum::<f64>());
    let per = (1.0 - PI / 4.0) * r * r;
    let convex: f64 = legs.iter().sum();
    let concave = 3.0 * s;
    match order {
        MixedOrder::ConvexFirst => {
            plain - per * convex - cut() * r.powi(3)
                + per * (concave - 3.0 * r)
                + FILLED * r.powi(3)
        }
        MixedOrder::ConcaveFirst => {
            plain + per * concave + cut() * r.powi(3)
                - per * (convex - 3.0 * r)
                - FILLED * r.powi(3)
        }
    }
}

fn surface(body: &Body, face: FaceId) -> &Surface {
    let id = body.face(face).surface.expect("a face with a surface");
    body.surface(id).def.as_basic().expect("a basic surface")
}

/// The unit normal of a face's surface at the point nearest `p`, and how
/// far that point is from `p`.
fn normal_at(body: &Body, face: FaceId, p: Point3) -> (Vec3, f64) {
    let surface = surface(body, face);
    let (u, v) = surface.parameters_of(p);
    let normal = surface.normal(u, v).expect("a normal");
    (normal, surface.point(u, v).distance(p))
}

/// The axes of the cylinders of radius `r` in the body.
fn axes(body: &Body, r: f64, tol: f64) -> Vec<(Point3, Vec3)> {
    (body.faces())
        .filter_map(|f| match surface(body, f) {
            Surface::Cylinder(c) if (c.radius - r).abs() <= tol => Some((c.point, c.axis)),
            _ => None,
        })
        .collect()
}

/// How many of the axes are `2 r` from `centre`: the rounds a ball of
/// radius `r` there touches from outside.
fn touched(centre: Point3, axes: &[(Point3, Vec3)], r: f64, tol: f64) -> usize {
    (axes.iter())
        .filter(|(point, axis)| {
            let along = (centre - *point).dot(*axis);
            ((*point + *axis * along).distance(centre) - 2.0 * r).abs() <= tol
        })
        .count()
}

/// Checks a rounded alternating corner of radius `r` on a body about
/// `size` across:
///
/// * the body is valid and has three fitted strips and one part of a sphere;
/// * the sphere's centre is `2 r` from three rounds' axes, so the ball
///   touches three rounds, and at every sampled point of every strip the
///   point one radius along the normal is `2 r` from two axes, so the strip
///   is where a ball rolling on two rounds has been;
/// * every edge of those four faces lies on both its faces and is smooth;
/// * every edge of the body is either smooth or plainly sharp.
fn assert_rolled(name: &str, body: &Body, r: f64, size: f64) {
    assert_eq!(check(body), [], "{name}");
    // The strips are fitted to the body's own precision, whatever its size.
    let near = body.res_linear().max(1e-9 * size);
    let axes = axes(body, r, near);
    let mut strips = 0;
    let mut balls = 0;
    let mut rolled = Vec::new();
    for face in body.faces() {
        match surface(body, face) {
            Surface::Nurbs(patch) => {
                strips += 1;
                rolled.push(face);
                for i in 0..=8 {
                    for j in 0..=8 {
                        let (s, v) = (f64::from(i) / 8.0, f64::from(j) / 8.0);
                        let (p, n) = (patch.point(s, v), patch.normal(s, v).unwrap());
                        let most = [1.0, -1.0]
                            .map(|side| touched(p + n * (side * r), &axes, r, near))
                            .into_iter()
                            .max();
                        assert!(
                            most >= Some(2),
                            "{name}: strip at ({s}, {v}) touches {most:?}"
                        );
                    }
                }
            }
            Surface::Sphere(ball) => {
                balls += 1;
                rolled.push(face);
                assert!(
                    (ball.radius - r).abs() <= near,
                    "{name}: ball of {}",
                    ball.radius
                );
                assert_eq!(touched(ball.centre, &axes, r, near), 3, "{name}: the ball");
            }
            _ => {}
        }
    }
    assert_eq!((strips, balls), (3, 1), "{name}: strips and balls");

    let mut smooth = 0;
    for edge in body.edges() {
        let faces = body.faces_of_edge(edge);
        let &[f, g] = &faces[..] else {
            panic!("{name}: an edge with {} faces", faces.len());
        };
        let (curve, _) = body.edge_curve(edge).unwrap();
        let span = body.edge_interval(edge).unwrap();
        let mut worst: f64 = 0.0;
        for k in 1..8 {
            let p = curve.point(span.at(f64::from(k) / 8.0));
            let ((a, off_a), (b, off_b)) = (normal_at(body, f, p), normal_at(body, g, p));
            assert!(
                off_a <= near && off_b <= near,
                "{name}: an edge {off_a} and {off_b} off"
            );
            worst = worst.max(a.cross(b).norm());
        }
        let on_rolled = rolled.contains(&f) || rolled.contains(&g);
        assert!(
            worst <= 1e-7 || (worst >= 0.5 && !on_rolled),
            "{name}: an edge whose faces turn by {worst}"
        );
        smooth += usize::from(worst <= 1e-7);
    }
    // Six straight blends with two edges of contact each, and three strips
    // with two each, three ends shared with a straight blend and three
    // with the ball.
    assert_eq!(smooth, 12 + 6 + 3 + 3, "{name}: smooth edges");
}

fn assert_volume(name: &str, body: &Body, expected: f64) {
    let found = mass_properties(body).unwrap().volume;
    assert!(
        (found - expected).abs() <= 1e-9 * expected.abs(),
        "{name}: volume {found}, expected {expected}"
    );
}

const ORDERS: [(MixedOrder, &str); 2] = [
    (MixedOrder::ConvexFirst, "convex first"),
    (MixedOrder::ConcaveFirst, "concave first"),
];

#[test]
fn the_teddy_bear_rounds_either_way() {
    // Blake Courter's test: legs 2 long and 2 square, rounds of radius 1.
    let body = teddy(2.0, [2.0; 3]);
    let edges = edges_at(&body, Point3::new(2.0, 2.0, 2.0), 1e-9);
    assert_eq!(edges.len(), 6);
    let mut volumes = Vec::new();
    for (order, name) in ORDERS {
        let rounded = blend_edges_ordered(&body, &edges, 1.0, order).unwrap();
        assert_rolled(name, &rounded, 1.0, 4.0);
        assert_volume(name, &rounded, expected(2.0, [2.0; 3], 1.0, order));
        assert_eq!(rounded.faces().count(), 22, "{name}");
        volumes.push(mass_properties(&rounded).unwrap());
    }
    // Each is the other turned inside out: what one takes from the bear
    // the other adds to it, and the surfaces are the same size.
    let [hollow, raised] = &volumes[..] else {
        unreachable!()
    };
    assert!(hollow.volume < 32.0 && raised.volume > 32.0);
    assert!((hollow.volume + raised.volume - 64.0).abs() <= 1e-9 * 64.0);
    // The area, worked out the same way as the volume: flat faces 54,
    // rounds 6 pi - 6 sqrt 2, the triangle of the ball 3 acos(1/3) - pi and
    // three strips of 1.112251511 each.
    for found in [hollow.area, raised.area] {
        assert!(
            (found - 68.252_314_678_287).abs() <= 1e-9 * found,
            "area {found}"
        );
    }
}

#[test]
fn the_convex_edges_go_first_unless_asked() {
    let body = teddy(2.0, [2.0; 3]);
    let edges = edges_at(&body, Point3::new(2.0, 2.0, 2.0), 1e-9);
    let plain = blend_edges(&body, &edges, 1.0).unwrap();
    assert_volume(
        "by default",
        &plain,
        expected(2.0, [2.0; 3], 1.0, MixedOrder::ConvexFirst),
    );
}

#[test]
fn radius_and_legs_need_not_match_the_bars() {
    for (s, legs, r) in [
        (2.0, [2.0, 2.0, 2.0], 0.25),
        (2.0, [2.0, 2.0, 2.0], 1.5),
        (3.0, [5.0, 4.0, 6.0], 0.75),
        (0.02, [0.03, 0.05, 0.025], 0.008),
        (50.8, [76.2, 101.6, 60.0], 12.7),
    ] {
        let body = teddy(s, legs);
        let edges = edges_at(&body, Point3::new(s, s, s), 1e-9 * s);
        for (order, way) in ORDERS {
            let name = format!("side {s}, legs {legs:?}, radius {r}, {way}");
            let rounded = blend_edges_ordered(&body, &edges, r, order)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_rolled(&name, &rounded, r, s + legs[2]);
            assert_volume(&name, &rounded, expected(s, legs, r, order));
        }
    }
}

#[test]
fn the_corner_may_face_any_way() {
    let mut body = teddy(2.0, [3.0, 2.5, 4.0]);
    let turn = Transform::rotation(Point3::new(0.3, -1.1, 0.7), Vec3::new(1.0, -2.0, 0.5), 0.83)
        .unwrap()
        .then(&Transform::translation(Vec3::new(-17.0, 4.5, 9.25)));
    body.transform(&turn);
    let corner = turn.point(Point3::new(2.0, 2.0, 2.0));
    let edges = edges_at(&body, corner, 1e-9);
    assert_eq!(edges.len(), 6);
    for (order, name) in ORDERS {
        let rounded = blend_edges_ordered(&body, &edges, 0.8, order).unwrap();
        assert_rolled(name, &rounded, 0.8, 6.0);
        assert_volume(name, &rounded, expected(2.0, [3.0, 2.5, 4.0], 0.8, order));
    }
}

#[test]
fn a_block_less_a_bear_rounds_as_the_bear_inside_out() {
    // The other side of the same corner: here the bear's convex edges are
    // concave, and its rounds run out through the block's faces.
    let block = block(&Frame::at(Point3::new(2.0, 2.0, 0.0)), 4.0, 4.0, 4.0).unwrap();
    let hollow = subtract(&block, &teddy(2.0, [2.0; 3])).unwrap();
    let edges = edges_at(&hollow, Point3::new(2.0, 2.0, 2.0), 1e-9);
    assert_eq!(edges.len(), 6);
    for ((order, name), other) in ORDERS
        .into_iter()
        .zip([MixedOrder::ConcaveFirst, MixedOrder::ConvexFirst])
    {
        let rounded = blend_edges_ordered(&hollow, &edges, 1.0, order).unwrap();
        assert_rolled(name, &rounded, 1.0, 4.0);
        assert_volume(name, &rounded, 64.0 - expected(2.0, [2.0; 3], 1.0, other));
    }
}

#[test]
fn a_skew_corner_is_still_refused() {
    // The bar along x leans: its edges at the corner are no longer square
    // to the cube's face, and a round stopped flat would stop in the wrong
    // place. Refusing is right until rounds can stop on a slant.
    let cube = block(&Frame::at(Point3::new(1.0, 1.0, 0.0)), 2.0, 2.0, 2.0).unwrap();
    let p = |y: f64, z: f64| Point3::new(2.0, y, z);
    let section = Profile::polygon(
        Vec3::X,
        &[p(0.0, 0.0), p(2.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)],
    );
    let x = extrude(&section.unwrap(), Vec3::new(2.0, 0.4, 0.0)).unwrap();
    let y = block(&Frame::at(Point3::new(1.0, 3.0, 0.0)), 2.0, 2.0, 2.0).unwrap();
    let z = block(&Frame::at(Point3::new(1.0, 1.0, 2.0)), 2.0, 2.0, 2.0).unwrap();
    let body = unite(&unite(&unite(&cube, &x).unwrap(), &y).unwrap(), &z).unwrap();
    assert_eq!(check(&body), []);
    let edges = edges_at(&body, Point3::new(2.0, 2.0, 2.0), 1e-9);
    assert_eq!(edges.len(), 6);
    for (order, name) in ORDERS {
        let refused = blend_edges_ordered(&body, &edges, 0.5, order);
        assert!(
            matches!(
                refused,
                Err(BlendError::Boolean(_) | BlendError::Unsupported(..))
            ),
            "{name}: {refused:?}"
        );
    }
}

/// The bear with a hole of radius 0.1 drilled along y, from below the
/// cube to the middle of the y leg, at the given x and z.
fn drilled(x: f64, z: f64) -> Body {
    let half = Profile::polygon(
        Vec3::Z,
        &[
            Point3::new(x, -1.0, z),
            Point3::new(x + 0.1, -1.0, z),
            Point3::new(x + 0.1, 3.0, z),
            Point3::new(x, 3.0, z),
        ],
    )
    .unwrap();
    let drill = revolve(&half, Point3::new(x, 0.0, z), Vec3::Y).unwrap();
    subtract(&teddy(2.0, [2.0; 3]), &drill).unwrap()
}

#[test]
fn nothing_else_may_stand_near_the_corner() {
    // The corner is joined up without cutting, so nothing else of the body
    // may stand where that is done. A hole through the cube 0.4 from the
    // corner is refused; the same hole 1.4 away is no trouble.
    let corner = Point3::new(2.0, 2.0, 2.0);
    let near = drilled(1.6, 1.6);
    assert!(matches!(
        blend_edges(&near, &edges_at(&near, corner, 1e-9), 1.0),
        Err(BlendError::TooLarge(_))
    ));
    let far = drilled(0.6, 0.6);
    let rounded = blend_edges(&far, &edges_at(&far, corner, 1e-9), 1.0).unwrap();
    assert_eq!(check(&rounded), []);
    assert_volume(
        "far hole",
        &rounded,
        expected(2.0, [2.0; 3], 1.0, MixedOrder::ConvexFirst) - PI * 0.01 * 3.0,
    );
}

#[test]
fn the_faces_joined_up_keep_within_reach_of_the_corner() {
    // What the clearance asked for above rests on: every strip and the
    // part of the ball lie within one radius of the corner along each of
    // its three directions.
    let corner = Point3::new(2.0, 2.0, 2.0);
    let body = teddy(2.0, [2.0; 3]);
    let edges = edges_at(&body, corner, 1e-9);
    for (order, name) in ORDERS {
        let rounded = blend_edges_ordered(&body, &edges, 1.0, order).unwrap();
        let mut farthest: f64 = 0.0;
        for face in rounded.faces() {
            if !matches!(
                surface(&rounded, face),
                Surface::Nurbs(_) | Surface::Sphere(_)
            ) {
                continue;
            }
            for &ring in &rounded.face(face).loops {
                for &fin in rounded.loop_(ring).fins() {
                    let line = rounded
                        .edge_polyline(rounded.fin(fin).edge, f64::INFINITY, PI / 32.0)
                        .unwrap();
                    for point in line.points {
                        let d = point - corner;
                        farthest = farthest.max(d.x.abs()).max(d.y.abs()).max(d.z.abs());
                    }
                }
            }
        }
        assert!(farthest > 0.9, "{name}: {farthest}");
        assert!(farthest <= 1.0 + 1e-9, "{name}: {farthest}");
    }
}
