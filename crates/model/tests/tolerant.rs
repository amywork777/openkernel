//! Tolerant edges: fins that carry their own curves in the surfaces of
//! their faces, and trimmed curves that say which part of a curve is meant.

use openkernel_geom::{
    Circle, Curve, KnotVector, Line, NurbsCurve, Plane, SpCurve, Surface, TrimmedCurve,
};
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    block, cylinder, intersect, mass_properties, subtract, tessellate, unite, FacetOptions,
};
use openkernel_topo::{check, compare, Body, EdgeId, FaultCode, FinId, Sense};
use std::collections::BTreeSet;

fn codes(body: &Body) -> BTreeSet<FaultCode> {
    check(body).into_iter().map(|fault| fault.code).collect()
}

fn cube() -> Body {
    block(&Frame::world(), 2.0, 2.0, 2.0).unwrap()
}

/// Gives a fin a trimmed SP-curve from its start vertex to its end vertex
/// in the surface of its face: straight in the surface's parameters, or
/// bowed sideways there by `bow` in the middle.
fn give_fin_curve(body: &mut Body, fin: FinId, bow: f64) {
    let held = body.fin(fin).clone();
    let [start, end] = body.edge_ends(held.edge).unwrap();
    let (from, to) = if held.sense.is_positive() {
        (start, end)
    } else {
        (end, start)
    };
    let face = body.loop_(held.loop_id).face;
    let surface = body.surface(body.face(face).surface.unwrap());
    let surface = surface.def.as_basic().unwrap().clone();
    let at = |p: Point3| {
        let (u, v) = surface.parameters_of(p);
        Vec3::new(u, v, 0.0)
    };
    let (a, b) = (at(body.position(from)), at(body.position(to)));
    let across = Vec3::new(-(b - a).y, (b - a).x, 0.0).normalized().unwrap();
    let uv = NurbsCurve::new(
        2,
        KnotVector::bezier(2, 0.0, 1.0).unwrap(),
        vec![a, a.lerp(b, 0.5) + across * 2.0 * bow, b],
        None,
    )
    .unwrap();
    let sp = SpCurve::new(surface, uv).unwrap();
    let trimmed = TrimmedCurve::new(Curve::Sp(sp), 0.0, 1.0).unwrap();
    let curve = body.add_curve(trimmed, Sense::Positive);
    body.set_fin_curve(fin, Some(curve));
}

/// Makes an edge tolerant: its own curve goes and each fin gets one.
fn make_tolerant(body: &mut Body, edge: EdgeId, tolerance: f64, bows: [f64; 2]) {
    body.set_edge_curve(edge, None);
    body.set_edge_tolerance(edge, Some(tolerance)).unwrap();
    for (fin, bow) in body.edge(edge).fins.clone().into_iter().zip(bows) {
        give_fin_curve(body, fin, bow);
    }
}

#[test]
fn mass_uses_each_tolerant_fin_trace_on_its_own_face() {
    let measured = |bows| {
        let mut body = cube();
        let edge = body.edges().next().unwrap();
        make_tolerant(&mut body, edge, 1e-4, bows);
        assert!(check(&body).is_empty(), "{:?}", check(&body));
        mass_properties(&body).unwrap().volume
    };
    let first_fin_bowed = measured([1e-5, 0.]);
    let second_fin_bowed = measured([0., 1e-5]);
    assert!(
        (first_fin_bowed - second_fin_bowed).abs() < 1e-10,
        "swapping equivalent face traces changed volume: {first_fin_bowed} vs {second_fin_bowed}"
    );
    assert!((first_fin_bowed - 8.).abs() > 1e-8);
}

#[test]
fn a_block_with_a_tolerant_edge_is_still_a_block() {
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    make_tolerant(&mut body, edge, 1e-5, [0.0, 0.0]);
    assert_eq!(check(&body), []);
    // The edge's curve is its first fin's, turned to run with the edge.
    let (curve, sense) = body.edge_curve(edge).unwrap();
    let interval = body.edge_interval(edge).unwrap();
    let [start, end] = body.edge_ends(edge).unwrap();
    assert!(curve.point(interval.start).distance(body.position(start)) < 1e-12);
    assert!(curve.point(interval.end).distance(body.position(end)) < 1e-12);
    assert_eq!(sense.is_positive(), interval.end > interval.start);
    for &fin in &body.edge(edge).fins {
        let (curve, _) = body.fin_curve(fin).unwrap();
        let interval = body.fin_interval(fin).unwrap();
        let from = if body.fin(fin).sense.is_positive() {
            start
        } else {
            end
        };
        assert!(curve.point(interval.start).distance(body.position(from)) < 1e-12);
    }

    let mass = mass_properties(&body).unwrap();
    assert!((mass.volume - 8.0).abs() < 1e-9);
    assert!((mass.area - 24.0).abs() < 1e-9);
    let mesh = tessellate(&body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed());
    assert_eq!(compare(&body, &body.clone()), Ok(()));

    // Moved, grown and mirrored, it is still valid and eight times the size.
    let turn = Transform::rotation(Point3::ZERO, Vec3::new(0.6, 0.0, 0.8), 0.9).unwrap();
    let grow = Transform::scaling(Vec3::new(1.0, 2.0, 3.0), 2.0).unwrap();
    let mirror = Transform::reflection(Vec3::new(0.3, 0.0, 0.0), Vec3::X).unwrap();
    for t in [turn, grow, mirror, turn.then(&grow).then(&mirror)] {
        let mut image = body.clone();
        image.transform(&t);
        assert_eq!(check(&image), [], "{t:?}");
        let volume = mass_properties(&image).unwrap().volume;
        let expected = 8.0 * t.scale().powi(3);
        assert!((volume - expected).abs() < 1e-9 * expected, "{t:?}");
        assert!(compare(&body, &image).is_err() || t.scale() == 1.0);
    }
}

#[test]
fn fin_curves_may_differ_by_the_tolerance_and_no_more() {
    // One fin's curve bows 2e-6 into its face, so the two fins' curves are
    // that far apart in the middle.
    let build = |tolerance: f64| {
        let mut body = cube();
        let edge = body.edges().next().unwrap();
        make_tolerant(&mut body, edge, tolerance, [0.0, 2e-6]);
        body
    };
    let loose = build(1e-5);
    assert_eq!(check(&loose), []);
    let mass = mass_properties(&loose).unwrap();
    assert!((mass.volume - 8.0).abs() < 1e-4);
    assert!(tessellate(&loose, &FacetOptions::default())
        .unwrap()
        .is_closed());

    let tight = build(1e-7);
    assert_eq!(codes(&tight), [FaultCode::ToleranceMismatch].into());
}

#[test]
fn fin_curves_must_lie_in_their_faces_and_end_at_the_vertices() {
    // A curve in a plane a little off the face's plane.
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    make_tolerant(&mut body, edge, 1e-2, [0.0, 0.0]);
    let fin = body.edge(edge).fins[1];
    let face = body.loop_(body.fin(fin).loop_id).face;
    let Some(openkernel_geom::Surface::Plane(plane)) = body
        .surface(body.face(face).surface.unwrap())
        .def
        .as_basic()
        .cloned()
    else {
        panic!("a block has planar faces");
    };
    let lifted = Plane::new(
        plane.point + plane.normal * 1e-3,
        plane.normal,
        plane.x_axis,
    )
    .unwrap();
    let Some(Curve::Trimmed(trimmed)) = body.fin_curve(fin).map(|(c, _)| c.clone()) else {
        panic!("the fin has a trimmed curve");
    };
    let Curve::Sp(sp) = trimmed.basis() else {
        panic!("on an SP-curve");
    };
    let off = SpCurve::new(lifted.into(), sp.uv_curve().clone()).unwrap();
    let off = TrimmedCurve::new(Curve::Sp(off), 0.0, 1.0).unwrap();
    let curve = body.add_curve(off, Sense::Positive);
    body.set_fin_curve(fin, Some(curve));
    // Its ends are as far from the vertices, which is a fault of its own
    // until the vertices allow for it.
    let both = [FaultCode::VertexOffCurve, FaultCode::EdgeOffSurface];
    assert_eq!(codes(&body), both.into());
    for vertex in body.edge_ends(edge).unwrap() {
        body.set_vertex_tolerance(vertex, Some(2e-3)).unwrap();
    }
    assert_eq!(codes(&body), [FaultCode::EdgeOffSurface].into());

    // A curve that stops short of the vertex.
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    make_tolerant(&mut body, edge, 1e-5, [0.0, 0.0]);
    let fin = body.edge(edge).fins[1];
    let Some(Curve::Trimmed(trimmed)) = body.fin_curve(fin).map(|(c, _)| c.clone()) else {
        panic!("the fin has a trimmed curve");
    };
    let short = TrimmedCurve::new(trimmed.basis().clone(), 0.0, 0.9).unwrap();
    let curve = body.add_curve(short, Sense::Positive);
    body.set_fin_curve(fin, Some(curve));
    assert_eq!(codes(&body), [FaultCode::VertexOffCurve].into());

    // A tolerant edge needs a curve on every fin.
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    make_tolerant(&mut body, edge, 1e-5, [0.0, 0.0]);
    let fin = body.edge(edge).fins[0];
    body.set_fin_curve(fin, None);
    assert_eq!(codes(&body), [FaultCode::ToleranceMismatch].into());
}

#[test]
fn a_trimmed_curve_says_what_an_accurate_edge_covers() {
    // The vertices are tolerant and a little off the line, so the trimmed
    // curve, not their projections, fixes the interval.
    for sense in [Sense::Positive, Sense::Negative] {
        let mut body = cube();
        let edge = body.edges().next().unwrap();
        let [start, end] = body.edge_ends(edge).unwrap();
        let (from, to) = (body.position(start), body.position(end));
        let line = Line::through(from, to).unwrap();
        // The curve runs the way of the edge in the sense given.
        let (basis, low, high) = if sense.is_positive() {
            (line, 0.0, 2.0)
        } else {
            (Line::through(to, from).unwrap(), 0.0, 2.0)
        };
        let trimmed = TrimmedCurve::new(basis.into(), low, high).unwrap();
        let curve = body.add_curve(trimmed, sense);
        body.set_edge_curve(edge, Some(curve));
        for vertex in [start, end] {
            body.set_vertex_tolerance(vertex, Some(1e-5)).unwrap();
        }
        assert_eq!(check(&body), [], "{sense:?}");
        let interval = body.edge_interval(edge).unwrap();
        let expected = if sense.is_positive() {
            (0.0, 2.0)
        } else {
            (2.0, 0.0)
        };
        assert_eq!((interval.start, interval.end), expected);
        let (curve, _) = body.edge_curve(edge).unwrap();
        assert!(curve.point(interval.start).distance(from) < 1e-12);
        assert!(curve.point(interval.end).distance(to) < 1e-12);
        let mass = mass_properties(&body).unwrap();
        assert!((mass.volume - 8.0).abs() < 1e-9);
        assert!(tessellate(&body, &FacetOptions::default())
            .unwrap()
            .is_closed());
    }
}

/// How many edges of a body are tolerant.
fn tolerant_edges(body: &Body) -> usize {
    (body.edges())
        .filter(|&e| body.edge(e).tolerance.is_some())
        .count()
}

/// A cube of side `size` centred on a point.
fn cube_about(centre: Point3, size: f64) -> Body {
    let corner = centre - Vec3::new(0.0, 0.0, 0.5 * size);
    block(&Frame::at(corner), size, size, size).unwrap()
}

fn assert_fin_traces(input: &Body, original: EdgeId, out: &Body, whole: EdgeId) {
    assert_eq!(input.edge(original).tolerance, out.edge(whole).tolerance);
    for &fin in &input.edge(original).fins {
        let (curve, sense) = input.fin_curve(fin).unwrap();
        let endpoint = input.position(input.fin_vertex(fin).unwrap());
        assert!(
            out.edge(whole).fins.iter().any(|&new| {
                let (copied, way) = out.fin_curve(new).unwrap();
                let end = out.position(out.fin_vertex(new).unwrap());
                curve == copied && (sense == way) == (endpoint == end)
            }),
            "a surviving trace was refitted or reversed incorrectly"
        );
    }
}

#[test]
fn subtraction_reverses_the_fin_curves_on_a_tolerant_cavity() {
    let mut inner = cube();
    let edge = inner.edges().next().unwrap();
    make_tolerant(&mut inner, edge, 1e-5, [1e-6, -2e-6]);
    let outer = cube_about(Vec3::Z, 5.);
    let cut = subtract(&outer, &inner).unwrap();
    assert_eq!(check(&cut), []);
    let whole = cut
        .edges()
        .find(|&e| cut.edge(e).tolerance.is_some())
        .unwrap();
    assert_fin_traces(&inner, edge, &cut, whole);
}

#[test]
fn booleans_keep_tolerant_edges_tolerant() {
    for bows in [[0.0, 0.0], [0.0, 2e-6], [-1.5e-6, 1.5e-6]] {
        // How far the result may be from the exact one.
        let slack = if bows == [0.0, 0.0] { 1e-9 } else { 1e-4 };
        let mut body = cube();
        let edge = body.edges().next().unwrap();
        make_tolerant(&mut body, edge, 1e-5, bows);
        assert_eq!(check(&body), []);
        let [start, end] = body.edge_ends(edge).unwrap();
        let (from, to) = (body.position(start), body.position(end));
        let middle = from.lerp(to, 0.5);
        let centre = Vec3::new(0.0, 0.0, 1.0);

        // A notch out of the middle of the edge leaves both ends of it,
        // each still tolerant with a curve on both its fins.
        let notch = cube_about(middle, 0.5);
        let notched = subtract(&body, &notch).unwrap();
        assert_eq!(check(&notched), [], "{bows:?}");
        assert_eq!(tolerant_edges(&notched), 2);
        let volume = mass_properties(&notched).unwrap().volume;
        assert!((volume - (8.0 - 0.125 / 4.0)).abs() < slack, "{volume}");
        assert!(tessellate(&notched, &FacetOptions::default())
            .unwrap()
            .is_closed());
        for e in notched
            .edges()
            .filter(|&e| notched.edge(e).tolerance.is_some())
        {
            assert_eq!(notched.edge(e).curve, None);
            for &fin in &notched.edge(e).fins {
                let (curve, _) = notched.fin_curve(fin).unwrap();
                assert!(matches!(curve, Curve::Trimmed(_)));
            }
        }

        // The part of the notch inside the block has a piece of the edge.
        let quarter = intersect(&body, &notch).unwrap();
        assert_eq!(check(&quarter), [], "{bows:?}");
        assert_eq!(tolerant_edges(&quarter), 1);
        let volume = mass_properties(&quarter).unwrap().volume;
        assert!((volume - 0.125 / 4.0).abs() < slack, "{volume}");

        // A block over the far corner leaves the edge whole.
        let far = cube_about(centre + (centre - middle) * 1.0, 1.0);
        let joined = unite(&body, &far).unwrap();
        assert_eq!(check(&joined), [], "{bows:?}");
        assert_eq!(tolerant_edges(&joined), 1);
        let whole = (joined.edges())
            .find(|&e| joined.edge(e).tolerance.is_some())
            .unwrap();
        let ends = joined.edge_ends(whole).unwrap().map(|v| joined.position(v));
        assert!(ends.contains(&from) && ends.contains(&to));

        // The far operation must retain both independently bowed UV
        // traces, even if the output edge itself runs the other way.
        assert_fin_traces(&body, edge, &joined, whole);

        // A block that swallows the edge leaves nothing tolerant, and the
        // operands may come in either order.
        let cover = cube_about(middle, 3.0);
        let rest = subtract(&body, &cover).unwrap();
        assert_eq!(check(&rest), [], "{bows:?}");
        assert_eq!(tolerant_edges(&rest), 0);
        let common = intersect(&cover, &body).unwrap();
        assert_eq!(check(&common), [], "{bows:?}");
        assert_eq!(tolerant_edges(&common), 1);

        // The result of one operation goes into the next.
        let again = subtract(&notched, &far).unwrap();
        assert_eq!(check(&again), [], "{bows:?}");
        assert_eq!(tolerant_edges(&again), 2);
    }
}

#[test]
fn booleans_trim_a_trimmed_curve_again() {
    // An accurate edge on a trimmed line between tolerant vertices, cut in
    // the middle: each piece covers its own part of the line.
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    let [start, end] = body.edge_ends(edge).unwrap();
    let (from, to) = (body.position(start), body.position(end));
    let trimmed = TrimmedCurve::new(Line::through(from, to).unwrap().into(), 0.0, 2.0).unwrap();
    let curve = body.add_curve(trimmed, Sense::Positive);
    body.set_edge_curve(edge, Some(curve));
    for vertex in [start, end] {
        body.set_vertex_tolerance(vertex, Some(1e-5)).unwrap();
    }
    assert_eq!(check(&body), []);
    let notched = subtract(&body, &cube_about(from.lerp(to, 0.5), 0.5)).unwrap();
    assert_eq!(check(&notched), []);
    let volume = mass_properties(&notched).unwrap().volume;
    assert!((volume - (8.0 - 0.125 / 4.0)).abs() < 1e-9);
    let mut spans: Vec<(f64, f64)> = (notched.edges())
        .filter_map(|e| match notched.edge_curve(e)? {
            (Curve::Trimmed(t), _) => Some((t.interval().low, t.interval().high)),
            _ => None,
        })
        .collect();
    spans.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(spans.len(), 2);
    assert!((spans[0].0 - 0.0).abs() < 1e-12 && (spans[0].1 - 0.75).abs() < 1e-9);
    assert!((spans[1].0 - 1.25).abs() < 1e-9 && (spans[1].1 - 2.0).abs() < 1e-12);
    // The tolerant vertices are still tolerant.
    let loose = (notched.vertices())
        .filter(|&v| notched.vertex(v).tolerance.is_some())
        .count();
    assert_eq!(loose, 2);
}

#[test]
fn a_rim_of_spline_arcs_measures_as_a_circle() {
    // The top rim of a cylinder as a tolerant edge: in the cap a circle of
    // four rational arcs, in the wall a straight line once round. Either
    // may be the first fin's curve, and whichever is, what is integrated
    // along it is smooth only between its knots.
    use std::f64::consts::TAU;
    for shift in [0.0, 0.25] {
        let mut body = cylinder(&Frame::world(), 2.0, 3.0).unwrap();
        let rim = (body.edges())
            .find(|&e| body.edge_curve(e).unwrap().0.point(0.0).z == 3.0)
            .unwrap();
        body.set_edge_curve(rim, None);
        body.set_edge_tolerance(rim, Some(1e-6)).unwrap();
        for fin in body.edge(rim).fins.clone() {
            let face = body.face(body.fin_face(fin));
            let surface = body.surface(face.surface.unwrap());
            let surface = surface.def.as_basic().unwrap().clone();
            let (uv, sense, shift) = match surface {
                Surface::Cylinder(_) => (
                    NurbsCurve::segment(Vec3::new(0.0, 3.0, 0.0), Vec3::new(TAU, 3.0, 0.0))
                        .unwrap(),
                    Sense::Negative,
                    shift,
                ),
                Surface::Plane(_) => (
                    NurbsCurve::circle(&Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 2.0).unwrap())
                        .unwrap(),
                    Sense::Positive,
                    0.0,
                ),
                _ => unreachable!(),
            };
            let sp = SpCurve::new(surface, uv).unwrap();
            let domain = sp.range().interval;
            let shift = shift * domain.length();
            let trimmed =
                TrimmedCurve::new(Curve::Sp(sp), domain.low - shift, domain.high - shift).unwrap();
            let curve = body.add_curve(trimmed, sense);
            body.set_fin_curve(fin, Some(curve));
        }
        assert_eq!(check(&body), [], "{shift}");
        let mass = mass_properties(&body).unwrap();
        assert!((mass.volume - 6.0 * TAU).abs() < 1e-9, "{}", mass.volume);
        assert!((mass.area - 10.0 * TAU).abs() < 1e-9, "{}", mass.area);
        assert!(tessellate(&body, &FacetOptions::default())
            .unwrap()
            .is_closed());
    }
}

#[test]
fn nearest_tracks_both_trimmed_surface_curves() {
    let mut body = cube();
    let edge = body.edges().next().unwrap();
    make_tolerant(&mut body, edge, 1e-5, [0.0, 2e-6]);
    assert_eq!(check(&body), []);
    let probe = openkernel_model::Probe::new(&body).unwrap();
    for &fin in &body.edge(edge).fins {
        let curve = body.fin_curve(fin).unwrap().0;
        for t in [0.2, 0.37, 0.5, 0.91] {
            let point = curve.point(t);
            let hit = probe.nearest(point);
            assert!(hit.distance < 2e-10, "{hit:?}");
            assert_eq!(hit.on, edge.into());
        }
    }
}
