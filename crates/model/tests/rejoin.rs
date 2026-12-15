//! Bodies cut apart and united again come back as they were: faces of the
//! two bodies on one surface become one face, and edges that carry on
//! from each other, along a line or round a circle or an ellipse, become
//! one edge.

use std::f64::consts::PI;

use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, cone, cylinder, intersect, mass_properties, sphere, subtract, tessellate, torus, unite,
    FacetOptions,
};
use openkernel_topo::{check, Body};

/// A body that passes the checker and facets to a closed mesh, with the
/// faces, edges and vertices it should have.
fn sound(body: &Body, counts: [usize; 3]) {
    assert_eq!(check(body), vec![]);
    let had = [
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    ];
    assert_eq!(had, counts);
    let mesh = tessellate(body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed());
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-9 * b.abs().max(1.0), "{a} is not {b}");
}

/// The volume and area of a body.
fn size(body: &Body) -> (f64, f64) {
    let mass = mass_properties(body).unwrap();
    (mass.volume, mass.area)
}

/// A block that holds everything with `x` at least `from` and, when
/// `quarter` is set, `y` at least 0 as well.
fn beyond(from: f64, quarter: bool) -> Body {
    let (y, depth) = if quarter { (10.0, 20.0) } else { (0.0, 40.0) };
    block(
        &Frame::at(Vec3::new(from + 10.0, y, -10.0)),
        20.0,
        depth,
        20.0,
    )
    .unwrap()
}

/// The two parts of a body on either side of a cut.
fn parted(body: &Body, tool: &Body) -> [Body; 2] {
    [
        intersect(body, tool).unwrap(),
        subtract(body, tool).unwrap(),
    ]
}

#[test]
fn halves_of_a_rod_make_the_rod() {
    let rod = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let [a, b] = parted(&rod, &beyond(0.0, false));
    sound(&a, [4, 6, 4]);
    // Each rim is two half circles of the two bodies, which become a ring
    // with no vertex, as the rod had.
    let whole = unite(&a, &b).unwrap();
    sound(&whole, [3, 2, 0]);
    assert!(whole.edges().all(|e| whole.edge(e).ends.is_none()));
    let (volume, area) = size(&whole);
    close(volume, 2.0 * PI);
    close(area, 6.0 * PI);
    // A quarter and the rest, whose arcs are of different lengths.
    let [quarter, rest] = parted(&rod, &beyond(0.0, true));
    sound(&unite(&quarter, &rest).unwrap(), [3, 2, 0]);
    sound(&unite(&rest, &quarter).unwrap(), [3, 2, 0]);
}

#[test]
fn arcs_that_do_not_close_join_into_one_arc() {
    let rod = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let [half, _] = parted(&rod, &beyond(0.0, false));
    let [quarter, other] = parted(&half, &beyond(0.0, true));
    sound(&quarter, [5, 9, 6]);
    let again = unite(&quarter, &other).unwrap();
    sound(&again, [4, 6, 4]);
    let (volume, area) = size(&again);
    close(volume, PI);
    close(area, 3.0 * PI + 4.0);
}

#[test]
fn circles_that_run_opposite_ways_join() {
    // The same rod made from the other end: its circles turn the other way.
    let rod = cylinder(&Frame::world(), 1.0, 2.0).unwrap();
    let down = Frame::from_z(Vec3::new(0.0, 0.0, 2.0), Vec3::new(0.0, 0.0, -1.0)).unwrap();
    let turned = cylinder(&down, 1.0, 2.0).unwrap();
    let [a, _] = parted(&rod, &beyond(0.0, false));
    let [_, b] = parted(&turned, &beyond(0.0, false));
    for whole in [unite(&a, &b).unwrap(), unite(&b, &a).unwrap()] {
        sound(&whole, [3, 2, 0]);
        close(size(&whole).0, 2.0 * PI);
    }
}

#[test]
fn halves_of_a_slanted_cut_join_round_its_ellipse() {
    // A rod cut off at 45°: its top edge is an ellipse.
    let rod = cylinder(&Frame::world(), 1.0, 4.0).unwrap();
    let slant = Frame::from_z(Vec3::new(0.0, 0.0, 2.0), Vec3::new(1.0, 0.0, 1.0)).unwrap();
    let cut = subtract(&rod, &block(&slant, 8.0, 8.0, 4.0).unwrap()).unwrap();
    sound(&cut, [3, 2, 0]);
    let (volume, area) = size(&cut);
    close(volume, 2.0 * PI);
    // Across the long way and across the short way of the ellipse.
    for tool in [
        beyond(0.0, false),
        block(&Frame::at(Vec3::new(0.0, 10.0, -10.0)), 40.0, 20.0, 20.0).unwrap(),
    ] {
        let [a, b] = parted(&cut, &tool);
        let whole = unite(&a, &b).unwrap();
        sound(&whole, [3, 2, 0]);
        let (again, skin) = size(&whole);
        close(again, volume);
        close(skin, area);
    }
}

#[test]
fn halves_of_a_cone_keep_its_apex() {
    let spike = cone(&Frame::world(), 1.0, 0.0, 2.0).unwrap();
    let [a, b] = parted(&spike, &beyond(0.0, false));
    sound(&a, [3, 4, 3]);
    // The generators the halves met along are gone, and the apex they ran
    // to is a vertex in a loop of its own, as the cone had it.
    let whole = unite(&a, &b).unwrap();
    sound(&whole, [2, 1, 1]);
    let apex = whole.vertices().next().unwrap();
    assert!(whole.position(apex).distance(Vec3::new(0.0, 0.0, 2.0)) < 1e-9);
    assert!(whole.edges_at(apex).is_empty());
    close(size(&whole).0, 2.0 * PI / 3.0);
    // A frustum has no apex to keep.
    let frustum = cone(&Frame::world(), 1.0, 0.5, 1.0).unwrap();
    let [a, b] = parted(&frustum, &beyond(0.0, false));
    sound(&unite(&a, &b).unwrap(), [3, 2, 0]);
}

#[test]
fn halves_of_a_ball_and_of_a_ring_leave_no_edge() {
    let ball = sphere(&Frame::world(), 1.0).unwrap();
    let [a, b] = parted(&ball, &beyond(0.0, false));
    sound(&unite(&a, &b).unwrap(), [1, 0, 0]);
    // Off centre, so that the rim is not a great circle.
    let [a, b] = parted(&ball, &beyond(0.4, false));
    sound(&unite(&a, &b).unwrap(), [1, 0, 0]);
    let ring = torus(&Frame::world(), 3.0, 1.0).unwrap();
    let [a, b] = parted(&ring, &beyond(0.0, false));
    sound(&a, [3, 2, 0]);
    sound(&unite(&a, &b).unwrap(), [1, 0, 0]);
}

#[test]
fn cut_and_rejoin_rational_rims() {
    use openkernel_geom::{Curve, NurbsCurve, TrimmedCurve};
    // Give one quadrant of a cylinder two rational rims. Keep the
    // original knot parameters through the cut, including a trim.
    let rod = cylinder(&Frame::world(), 2., 3.).unwrap();
    let mut sector = intersect(&rod, &beyond(0., true)).unwrap();
    for e in sector.edges().collect::<Vec<_>>() {
        let Some((Curve::Circle(circle), sense)) = sector.edge_curve(e) else {
            continue;
        };
        let span = sector.edge_interval(e).unwrap();
        let spline = Curve::Nurbs(
            NurbsCurve::arc(circle, span.start.min(span.end), span.start.max(span.end)).unwrap(),
        );
        let curve = if circle.centre.z > 1. {
            let interval = spline.range().interval;
            Curve::Trimmed(TrimmedCurve::new(spline, interval.low, interval.high).unwrap())
        } else {
            spline
        };
        let id = sector.add_curve(curve, sense);
        sector.set_edge_curve(e, Some(id));
    }
    sound(&sector, [5, 9, 6]);
    let [a, b] = parted(&sector, &beyond(0.7, false));
    for (x, y) in [(&a, &b), (&b, &a)] {
        let whole = unite(x, y).unwrap();
        sound(&whole, [5, 9, 6]);
        close(size(&whole).0, 3. * PI);
        for e in sector.edges() {
            let (curve, _) = sector.edge_curve(e).unwrap();
            if matches!(curve, Curve::Trimmed(_) | Curve::Nurbs(_)) {
                assert!(whole
                    .edges()
                    .any(|id| whole.edge_curve(id).is_some_and(|(c, _)| c == curve)));
            }
        }
    }
}

#[test]
fn cut_and_rejoin_a_spline_wall() {
    use openkernel_geom::{KnotVector, NurbsCurve};
    use openkernel_model::{extrude, Profile, ProfileSide};
    let a = Vec3::new(-2., 0., 0.);
    let b = Vec3::new(2., 0., 0.);
    let arc = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0., 1.).unwrap(),
        vec![a, -Vec3::Y, b],
        None,
    )
    .unwrap();
    let line = |to| ProfileSide::Line { to }.into();
    let section = Profile::with_curves(
        a,
        Vec3::Z,
        &[
            arc.into(),
            line(b + Vec3::Y * 2.),
            line(a + Vec3::Y * 2.),
            line(a),
        ],
    )
    .unwrap();
    let blank = extrude(&section, Vec3::Z * 2.).unwrap();
    let [left, right] = parted(&blank, &beyond(0.4, false));
    let whole = unite(&left, &right).unwrap();
    sound(&whole, [6, 12, 8]);
    close(size(&whole).0, size(&blank).0);
    close(size(&whole).1, size(&blank).1);
}
