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
/// `size` across, at a square corner: see [`assert_rolled_on`].
fn assert_rolled(name: &str, body: &Body, r: f64, size: f64) {
    assert_rolled_on(name, body, r, size, &[], 0);
}

/// Checks a rounded alternating corner of radius `r` on a body about
/// `size` across, whose faces lie on `planes`, each given by a point and a
/// normal, and where the ball rolls between a round and a face on its way
/// in along `turns` of the three edges of the second family:
///
/// * the body is valid and has a fitted strip for each edge and each such
///   turn, and one part of a sphere;
/// * the sphere's centre is `2 r` from three rounds' axes, so the ball
///   touches three rounds, and at every sampled point of every strip the
///   point one radius along the normal is `2 r` from two axes, or `2 r`
///   from one and `r` from a plane, so the strip is where a ball rolling on
///   two rounds, or on a round and a face, has been;
/// * no sampled point of a strip is inside the ball where it is at any
///   other, so no strip is folded over itself or runs through another;
/// * every edge of those faces lies on both its faces and is smooth;
/// * every edge of the body is either smooth or plainly sharp.
fn assert_rolled_on(
    name: &str,
    body: &Body,
    r: f64,
    size: f64,
    planes: &[(Point3, Vec3)],
    turns: usize,
) {
    assert_eq!(check(body), [], "{name}");
    // The strips are fitted to the body's own precision, whatever its size.
    let near = body.res_linear().max(1e-9 * size);
    let axes = axes(body, r, near);
    let rested = |centre: Point3| {
        (planes.iter())
            .filter(|(point, normal)| ((centre - *point).dot(*normal).abs() - r).abs() <= near)
            .count()
    };
    let mut strips = 0;
    let mut balls = 0;
    let mut rolled = Vec::new();
    let (mut swept, mut centres) = (Vec::new(), Vec::new());
    for face in body.faces() {
        match surface(body, face) {
            Surface::Nurbs(patch) => {
                strips += 1;
                rolled.push(face);
                for i in 0..=16 {
                    for j in 0..=16 {
                        let (s, v) = (f64::from(i) / 16.0, f64::from(j) / 16.0);
                        let (p, n) = (patch.point(s, v), patch.normal(s, v).unwrap());
                        let (most, centre) = [1.0, -1.0]
                            .map(|side| {
                                let centre = p + n * (side * r);
                                let rounds = touched(centre, &axes, r, near);
                                let rests = usize::from(rounds >= 1) * rested(centre).min(1);
                                (rounds + rests, centre)
                            })
                            .into_iter()
                            .max_by_key(|&(touches, _)| touches)
                            .unwrap();
                        assert!(most >= 2, "{name}: strip at ({s}, {v}) touches {most}");
                        swept.push(p);
                        centres.push(centre);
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
                centres.push(ball.centre);
            }
            _ => {}
        }
    }
    assert_eq!((strips, balls), (3 + turns, 1), "{name}: strips and balls");
    // The ball, wherever it has been, has no point of a strip inside it. A
    // strip that folds over itself has: where the ball's path bends more
    // tightly than the ball is round, the ball a little further on covers
    // what it has just swept.
    for &p in &swept {
        for &centre in &centres {
            let clear = p.distance(centre) - r;
            assert!(
                clear >= -near,
                "{name}: a strip's point {clear} inside the ball elsewhere"
            );
        }
    }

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
            worst <= 1e-7 || (worst >= 0.2 && !on_rolled),
            "{name}: an edge whose faces turn by {worst}"
        );
        smooth += usize::from(worst <= 1e-7);
    }
    // Six straight blends with two edges of contact each, and three strips
    // between rounds with two each, three ends shared with a straight
    // blend and three with the ball. A strip between a round and a face
    // has two edges of contact and an end of its own.
    assert_eq!(smooth, 12 + 6 + 3 + 3 + 3 * turns, "{name}: smooth edges");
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

/// A slab with a corner at `o` and edges `a`, `b` and `c` from it.
fn slab(o: Point3, a: Vec3, b: Vec3, c: Vec3) -> Body {
    let (a, b) = if a.cross(b).dot(c) > 0.0 {
        (a, b)
    } else {
        (b, a)
    };
    let base = Profile::polygon(
        a.cross(b).normalized().unwrap(),
        &[o, o + a, o + a + b, o + b],
    );
    extrude(&base.unwrap(), c).unwrap()
}

/// The bear with its bars askew: a slab of side `s` back from the corner at
/// the origin along each of three lines, and a bar of the same section
/// `legs[k]` long out along line `k`.
fn skew_bear(ways: [Vec3; 3], s: f64, legs: [f64; 3]) -> Body {
    let o = Point3::new(0.0, 0.0, 0.0);
    let [x, y, z] = ways.map(|w| w.normalized().unwrap());
    let mut body = slab(o, x * -s, y * -s, z * -s);
    for (k, leg) in legs.into_iter().enumerate() {
        let mut edges = [x * -s, y * -s, z * -s];
        edges[k] = [x, y, z][k] * leg;
        body = unite(&body, &slab(o, edges[0], edges[1], edges[2])).unwrap();
    }
    body
}

/// The planes of a skew bear's faces at the corner, and on how many of its
/// three inward edges the two rounds beside the edge reach unequally far
/// down it: there the ball comes to one round before the other, and rolls
/// between that round and a face in between.
fn skew_planes(ways: [Vec3; 3]) -> (Vec<(Point3, Vec3)>, usize) {
    let e = ways.map(|w| w.normalized().unwrap());
    let m = [0, 1, 2].map(|i| e[(i + 1) % 3].cross(e[(i + 2) % 3]).normalized().unwrap());
    let turns = (0..3)
        .filter(|&k| {
            let (i, j) = ((k + 1) % 3, (k + 2) % 3);
            // The normals as the corner has them, each on its line's side.
            let n = [0, 1, 2].map(|t| m[t] * m[t].dot(e[t]).signum());
            (n[i].dot(n[k]) - n[j].dot(n[k])).abs() > 1e-9
        })
        .count();
    let o = Point3::new(0.0, 0.0, 0.0);
    (m.iter().map(|&n| (o, n)).collect(), turns)
}

/// Corners whose three planes cross at other angles than right ones: one
/// bar leaning, all three leaning, each of those in a mirror, and three
/// that lean together and apart.
fn skew_corners() -> Vec<(&'static str, [Vec3; 3])> {
    let v = Vec3::new;
    vec![
        (
            "one leans",
            [v(1.0, 0.2, 0.0), v(0.0, 1.0, 0.0), v(0.0, 0.0, 1.0)],
        ),
        (
            "all lean",
            [v(1.0, 0.15, -0.1), v(-0.2, 1.0, 0.1), v(0.1, -0.25, 1.0)],
        ),
        (
            "all lean, mirrored",
            [v(-0.2, 1.0, 0.1), v(1.0, 0.15, -0.1), v(0.1, -0.25, 1.0)],
        ),
        (
            "leaning together",
            [v(1.0, 0.2, 0.2), v(0.2, 1.0, 0.2), v(0.2, 0.2, 1.0)],
        ),
        (
            "leaning apart",
            [
                v(1.0, -0.15, -0.15),
                v(-0.15, 1.0, -0.15),
                v(-0.15, -0.15, 1.0),
            ],
        ),
        (
            "leaning apart, one more",
            [
                v(1.0, -0.15, -0.3),
                v(-0.15, 1.0, -0.15),
                v(-0.15, -0.15, 1.0),
            ],
        ),
    ]
}

#[test]
fn a_skew_corner_rounds_either_way() {
    let o = Point3::new(0.0, 0.0, 0.0);
    for (corner, ways) in skew_corners() {
        let body = skew_bear(ways, 3.0, [4.0, 3.5, 3.0]);
        assert_eq!(check(&body), [], "{corner}");
        let plain = mass_properties(&body).unwrap().volume;
        let edges = edges_at(&body, o, 1e-9);
        assert_eq!(edges.len(), 6, "{corner}");
        let (planes, turns) = skew_planes(ways);
        let mut volumes = Vec::new();
        for (order, way) in ORDERS {
            let name = format!("{corner}, {way}");
            let rounded = blend_edges_ordered(&body, &edges, 0.75, order)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_rolled_on(&name, &rounded, 0.75, 7.0, &planes, turns);
            volumes.push(mass_properties(&rounded).unwrap().volume);
        }
        // Rounds off the convex edges take more than fillets in the
        // concave ones give back, whichever goes first: they are longer
        // here. And the family that goes second runs over the first, so
        // the corner is hollow one way and raised the other.
        assert!(
            volumes[0] < volumes[1] && volumes[1] < plain,
            "{corner}: {volumes:?}"
        );
    }
}

#[test]
fn a_skew_corner_inside_out_is_the_same_corner() {
    // What is left of a slab when the bear is taken out of it has the same
    // corner seen from the other side, and its rounds run out through the
    // slab's faces. Rounded one way it is the bear rounded the other way,
    // taken out of the same slab.
    let o = Point3::new(0.0, 0.0, 0.0);
    for (corner, ways) in skew_corners() {
        let [x, y, z] = ways.map(|w| w.normalized().unwrap());
        let bear = skew_bear(ways, 3.0, [3.0; 3]);
        let whole = slab(o - (x + y + z) * 3.0, x * 6.0, y * 6.0, z * 6.0);
        let all = mass_properties(&whole).unwrap().volume;
        let hollow = subtract(&whole, &bear).unwrap();
        let (planes, turns) = skew_planes(ways);
        for ((order, way), other) in ORDERS
            .into_iter()
            .zip([MixedOrder::ConcaveFirst, MixedOrder::ConvexFirst])
        {
            let name = format!("{corner}, inside out, {way}");
            let rounded = blend_edges_ordered(&hollow, &edges_at(&hollow, o, 1e-9), 0.75, order)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_rolled_on(&name, &rounded, 0.75, 6.0, &planes, turns);
            let turned = blend_edges_ordered(&bear, &edges_at(&bear, o, 1e-9), 0.75, other)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            let (found, rest) = (
                mass_properties(&rounded).unwrap().volume,
                mass_properties(&turned).unwrap().volume,
            );
            assert!(
                (found + rest - all).abs() <= 1e-9 * all,
                "{name}: {found} and {rest} of {all}"
            );
        }
    }
}

#[test]
fn a_corner_barely_skew_is_barely_other_than_square() {
    // A bar that leans by a thousandth of its length makes a corner whose
    // rounds differ from the square corner's, worked out by hand above, by
    // about as little.
    let o = Point3::new(0.0, 0.0, 0.0);
    for lean in [1e-3, -1e-3, 1e-5] {
        let ways = [
            Vec3::new(1.0, lean, 0.0),
            Vec3::new(0.0, 1.0, 0.5 * lean),
            Vec3::new(0.0, 0.0, 1.0),
        ];
        let body = skew_bear(ways, 2.0, [2.0; 3]);
        let plain = mass_properties(&body).unwrap().volume;
        for (order, way) in ORDERS {
            let name = format!("lean {lean}, {way}");
            let rounded = blend_edges_ordered(&body, &edges_at(&body, o, 1e-9), 1.0, order)
                .unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(check(&rounded), [], "{name}");
            let found = mass_properties(&rounded).unwrap().volume - plain;
            let square = expected(2.0, [2.0; 3], 1.0, order) - 32.0;
            assert!(
                (found - square).abs() <= 20.0 * lean.abs(),
                "{name}: {found} for {square}"
            );
        }
    }
}

#[test]
fn rounds_that_cross_too_sharply_are_refused() {
    // Between two rounds of radius r whose axes cross at an angle a, the
    // ball's centre goes round an ellipse that is bent, at its ends, to the
    // radius 2 r sin(a / 2). At 60 degrees that is the ball's own radius:
    // the middle of its strip stands still there, and at less it runs
    // backward, a strip folded over itself. Three bars that each lean a
    // quarter toward both others are at 60 degrees exactly.
    let o = Point3::new(0.0, 0.0, 0.0);
    let together = |lean: f64| {
        [
            Vec3::new(1.0, lean, lean),
            Vec3::new(lean, 1.0, lean),
            Vec3::new(lean, lean, 1.0),
        ]
    };
    let apart = |ways: [Vec3; 3]| {
        let e = ways.map(|w| w.normalized().unwrap());
        e[0].dot(e[1]).acos().to_degrees()
    };
    assert!((apart(together(0.25)) - 60.0).abs() < 1e-12);
    // A little short of that the corner rounds.
    let ways = together(0.24);
    let body = skew_bear(ways, 4.0, [4.0; 3]);
    let (planes, turns) = skew_planes(ways);
    for (order, way) in ORDERS {
        let name = format!("{:.1} degrees, {way}", apart(ways));
        let rounded = blend_edges_ordered(&body, &edges_at(&body, o, 1e-9), 0.5, order)
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_rolled_on(&name, &rounded, 0.5, 8.0, &planes, turns);
    }
    // At it and past it nothing is made, at any size.
    for lean in [0.25, 0.26, 0.3, 0.35, 0.4] {
        let ways = together(lean);
        let body = skew_bear(ways, 4.0, [4.0; 3]);
        assert_eq!(check(&body), [], "{lean}");
        for radius in [0.5, 0.2] {
            for (order, way) in ORDERS {
                let refused = blend_edges_ordered(&body, &edges_at(&body, o, 1e-9), radius, order);
                assert!(
                    matches!(refused, Err(BlendError::Unsupported(_, why)) if why.contains("too sharply")),
                    "{:.1} degrees, radius {radius}, {way}: {refused:?}",
                    apart(ways)
                );
            }
        }
    }
}

#[test]
fn a_corner_on_four_planes_is_still_refused() {
    // The bar along x leans, and the cube it leaves does not lean with it:
    // its edges at the corner do not carry the cube's on, and the faces
    // there lie on four planes. No ball's way round such a corner is worked
    // out, so refusing is right.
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
