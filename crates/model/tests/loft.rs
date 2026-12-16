//! Solids lofted through circles, ellipses and closed splines.

use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Interval, Point3, Vec3};
use openkernel_model::{
    block, boolean, loft, mass_properties, tessellate, BooleanOp, BooleanOptions, FacetOptions,
    LoftOptions, ModelError,
};
use openkernel_topo::{check, Body};
use std::f64::consts::PI;

const X: Vec3 = Vec3::X;
const Y: Vec3 = Vec3::Y;
const Z: Vec3 = Vec3::Z;

fn circle(centre: Point3, normal: Vec3, x_axis: Vec3, radius: f64) -> Curve {
    Curve::Circle(Circle::new(centre, normal, x_axis, radius).unwrap())
}

fn ellipse(centre: Point3, normal: Vec3, x_axis: Vec3, major: f64, minor: f64) -> Curve {
    Curve::Ellipse(Ellipse::new(centre, normal, x_axis, major, minor).unwrap())
}

fn at(z: f64) -> Point3 {
    Point3::new(0.0, 0.0, z)
}

/// A valid loft of one wall and two ends, whose facets close up.
#[track_caller]
fn assert_loft(name: &str, body: &Body) -> (f64, f64) {
    assert_eq!(check(body), [], "{name}");
    let census = body.census();
    assert_eq!(
        (census.faces, census.edges, census.vertices),
        (3, 2, 0),
        "{name}"
    );
    let mass = mass_properties(body).unwrap_or_else(|e| panic!("{name}: {e:?}"));
    let mesh = tessellate(body, &FacetOptions::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(mesh.is_closed(), "{name}: the mesh has gaps");
    (mass.volume, mass.area)
}

#[track_caller]
fn assert_close(name: &str, what: &str, got: f64, expected: f64) {
    assert!(
        (got - expected).abs() <= 1e-9 * expected.abs().max(1.0),
        "{name}: {what} {got} not {expected}"
    );
}

#[test]
fn circles_on_one_axis() {
    let options = LoftOptions::default();
    // Two equal circles make a cylinder, whichever way each was given.
    for (name, low, high) in [("up", Z, Z), ("down", -Z, -Z), ("mixed", -Z, Z)] {
        let sections = [circle(at(0.0), low, X, 1.5), circle(at(4.0), high, Y, 1.5)];
        let (volume, area) = assert_loft(name, &loft(&sections, &options).unwrap());
        assert_close(name, "volume", volume, PI * 1.5 * 1.5 * 4.0);
        assert_close(name, "area", area, 2.0 * PI * 1.5 * (1.5 + 4.0));
    }
    // Two unequal ones make the frustum of a cone.
    let sections = [circle(at(0.0), Z, X, 2.0), circle(at(3.0), Z, X, 1.0)];
    let body = loft(&sections, &options).unwrap();
    let (volume, area) = assert_loft("frustum", &body);
    assert_close("frustum", "volume", volume, PI * 3.0 * 7.0 / 3.0);
    let slant = 10.0_f64.sqrt();
    assert_close("frustum", "area", area, PI * (4.0 + 1.0 + 3.0 * slant));
    // The same in the other order is the same solid.
    let sections = [circle(at(3.0), Z, X, 1.0), circle(at(0.0), Z, X, 2.0)];
    let (volume, _) = assert_loft("frustum back", &loft(&sections, &options).unwrap());
    assert_close("frustum back", "volume", volume, PI * 7.0);
}

#[test]
fn the_wall_is_one_rational_face_on_the_given_rims() {
    let sections = [
        ellipse(at(0.0), Z, X, 2.0, 1.0),
        ellipse(Point3::new(1.0, 2.0, 4.0), Z, Y, 3.0, 2.0),
    ];
    let body = loft(&sections, &LoftOptions::default()).unwrap();
    assert_loft("ellipses", &body);
    let walls: Vec<_> = (body.faces())
        .filter_map(|face| {
            let surface = body.surface(body.face(face).surface.unwrap());
            match surface.def.as_basic() {
                Some(Surface::Nurbs(wall)) => Some(wall.clone()),
                _ => None,
            }
        })
        .collect();
    let [wall] = &walls[..] else {
        panic!("{} walls", walls.len())
    };
    assert_eq!((wall.u_degree(), wall.v_degree()), (2, 1));
    assert_eq!(wall.counts(), (9, 2));
    assert_eq!(wall.is_periodic(), (true, false));
    assert_eq!(
        wall.u_knots().distinct(),
        (
            vec![0.0, PI / 2.0, PI, 1.5 * PI, 2.0 * PI],
            vec![3, 2, 2, 2, 3]
        )
    );
    // The rims are the curves as they were given.
    let rims: Vec<Curve> = (body.edges())
        .map(|edge| {
            let curve = body.curve(body.edge(edge).curve.unwrap());
            curve.def.as_basic().unwrap().clone()
        })
        .collect();
    assert_eq!(rims, sections);
}

#[test]
fn ellipses_a_quarter_turn_apart() {
    // Two by one along x below, two by three along x above.
    let sections = [
        ellipse(at(0.0), Z, X, 2.0, 1.0),
        ellipse(Point3::new(1.0, 2.0, 4.0), Z, Y, 3.0, 2.0),
    ];
    // Aligned, the radii run straight from one section to the other, and
    // the sections between are ellipses of area π(2)(1 + 2t).
    let aligned = loft(&sections, &LoftOptions::default()).unwrap();
    let (volume, _) = assert_loft("aligned", &aligned);
    assert_close("aligned", "volume", volume, 16.0 * PI);
    // Unaligned, each starts on its own major axis. The half-diameters of
    // the sections between are (2 − 2t, 3t) and (−2t, 1 − t), which span
    // an area of π(2 − 4t + 8t²).
    let twisted = loft(
        &sections,
        &LoftOptions {
            align: false,
            ..LoftOptions::default()
        },
    )
    .unwrap();
    let (volume, _) = assert_loft("twisted", &twisted);
    assert_close("twisted", "volume", volume, 32.0 * PI / 3.0);
}

#[test]
fn three_sections_follow_given_parameters() {
    // Sections of a loft whose centre is (t, 2t², 4t) and whose radii are
    // 2 + t and 1 + t², at t = 0, ½ and 1.
    let section = |t: f64| {
        let centre = Point3::new(t, 2.0 * t * t, 4.0 * t);
        ellipse(centre, Z, X, 2.0 + t, 1.0 + t * t)
    };
    let sections = [section(0.0), section(0.5), section(1.0)];
    let options = LoftOptions {
        degree: 2,
        parameters: Some(vec![0.0, 0.5, 1.0]),
        ..LoftOptions::default()
    };
    let body = loft(&sections, &options).unwrap();
    let (volume, _) = assert_loft("given parameters", &body);
    // 4π ∫ (2 + t)(1 + t²) dt from 0 to 1.
    assert_close("given parameters", "volume", volume, 41.0 * PI / 3.0);

    // With parameters of its own the loft still goes through the sections.
    let body = loft(&sections, &LoftOptions::default()).unwrap();
    assert_loft("own parameters", &body);
}

#[test]
fn sections_in_tilted_planes() {
    // A quarter of a ring of radius 5 about the y axis through (5, 0, 0),
    // through five circles of radius 1: close to a quarter of a torus.
    let sections: Vec<Curve> = (0..5)
        .map(|k| {
            let angle = PI / 8.0 * k as f64;
            let (sin, cos) = angle.sin_cos();
            let centre = Point3::new(5.0 - 5.0 * cos, 0.0, 5.0 * sin);
            circle(centre, Vec3::new(sin, 0.0, cos), Y, 1.0)
        })
        .collect();
    let body = loft(&sections, &LoftOptions::default()).unwrap();
    let (volume, area) = assert_loft("elbow", &body);
    let quarter = PI * PI * 5.0 / 2.0;
    assert!((volume / quarter - 1.0).abs() < 2e-3, "volume {volume}");
    let skin = 2.0 * PI * PI * 5.0 / 2.0 + 2.0 * PI;
    assert!((area / skin - 1.0).abs() < 2e-3, "area {area}");

    // Circles given either way round, and turned about, loft without twist.
    let turned: Vec<Curve> = (0..5)
        .map(|k| {
            let angle = PI / 8.0 * k as f64;
            let (sin, cos) = angle.sin_cos();
            let centre = Point3::new(5.0 - 5.0 * cos, 0.0, 5.0 * sin);
            let normal = Vec3::new(sin, 0.0, cos) * if k % 2 == 0 { 1.0 } else { -1.0 };
            let x_axis = if k % 2 == 0 {
                Y
            } else {
                Vec3::new(cos, 0.0, -sin)
            };
            circle(centre, normal, x_axis, 1.0)
        })
        .collect();
    let again = loft(&turned, &LoftOptions::default()).unwrap();
    let (again_volume, again_area) = assert_loft("elbow turned", &again);
    assert_close("elbow turned", "volume", again_volume, volume);
    assert_close("elbow turned", "area", again_area, area);
}

/// A closed smooth outline with three lobes in the plane through `centre`
/// with normal `Z`, `size` times as large as the first, anticlockwise
/// about `Z` or the other way: a cubic with evenly spaced knots that run
/// on past its range, its first control points repeated at its end. It
/// starts on the x axis from its centre, between its first and third
/// control points.
fn lobed(centre: Point3, size: f64, anticlockwise: bool) -> NurbsCurve {
    let count = 12;
    let around = |i: usize| {
        let turn = 2.0 * PI * ((i + count - 1) % count) as f64 / count as f64;
        let t = if anticlockwise { turn } else { -turn };
        let r = size * (2.0 + 0.5 * (3.0 * t).cos());
        centre + X * (r * t.cos()) + Y * (r * t.sin())
    };
    let points: Vec<Point3> = (0..count + 3).map(around).collect();
    let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
    NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap()
}

/// The area inside a flat closed curve about `Z` and its length, from
/// many short chords, with the error of the chords taken off by doing it
/// again with twice as many (Richardson).
fn area_and_length(curve: &NurbsCurve) -> (f64, f64) {
    let domain = curve.domain();
    let with = |n: usize| {
        let at = |i: usize| curve.point(domain.at((i % n) as f64 / n as f64));
        (0..n).fold((0.0, 0.0), |(area, length), i| {
            let (a, b) = (at(i), at(i + 1));
            (area + 0.5 * (a.x * b.y - b.x * a.y), length + a.distance(b))
        })
    };
    let (coarse, fine) = (with(20_000), with(40_000));
    (
        (4.0 * fine.0 - coarse.0).abs() / 3.0,
        (4.0 * fine.1 - coarse.1) / 3.0,
    )
}

#[test]
fn splines_of_one_shape_make_prisms_and_tapers() {
    let low = lobed(at(0.0), 1.0, true);
    let (area, length) = area_and_length(&low);
    // The same outline twice is a prism on it, whichever way each goes round.
    for (name, first, second) in [
        ("both anticlockwise", true, true),
        ("both clockwise", false, false),
        ("one each way", false, true),
    ] {
        let sections = [
            Curve::Nurbs(lobed(at(0.0), 1.0, first)),
            Curve::Nurbs(lobed(at(3.0), 1.0, second)),
        ];
        let body = loft(&sections, &LoftOptions::default()).unwrap();
        let (volume, surface) = assert_loft(name, &body);
        assert!(
            (volume - 3.0 * area).abs() < 1e-7 * volume,
            "{name}: {volume}"
        );
        let expected = 2.0 * area + 3.0 * length;
        assert!(
            (surface - expected).abs() < 1e-7 * surface,
            "{name}: {surface}"
        );
    }
    // The outline and a copy half its size, joined by straight lines, is
    // a frustum on it: a third of the height times the two areas and
    // their geometric mean.
    let sections = [
        Curve::Nurbs(low.clone()),
        Curve::Nurbs(lobed(at(2.0), 0.5, true)),
    ];
    let body = loft(&sections, &LoftOptions::default()).unwrap();
    let (volume, _) = assert_loft("taper", &body);
    let expected = 2.0 / 3.0 * area * (1.0 + 0.25 + 0.5);
    assert!(
        (volume - expected).abs() < 1e-7 * volume,
        "{volume} not {expected}"
    );
    // The wall is cubic round the outline, turns with it, and its ends
    // are the outlines as they were given.
    let wall = (body.faces())
        .find_map(
            |face| match body.surface(body.face(face).surface?).def.as_basic()? {
                Surface::Nurbs(spline) => Some(spline.clone()),
                _ => None,
            },
        )
        .unwrap();
    assert_eq!((wall.u_degree(), wall.v_degree()), (3, 1));
    assert_eq!(wall.is_periodic(), (true, false));
    assert!(!wall.is_rational());
    let (round, own) = (wall.u_domain(), low.domain());
    for i in 0..60 {
        let s = i as f64 / 60.0;
        let apart = wall
            .point(round.at(s), wall.v_domain().low)
            .distance(low.point(own.at(s)));
        assert!(apart < 1e-11, "{apart}");
    }
}

#[test]
fn a_loft_through_splines_can_be_cut() {
    let low = lobed(at(0.0), 1.0, true);
    let (area, _) = area_and_length(&low);
    let sections = [Curve::Nurbs(low), Curve::Nurbs(lobed(at(3.0), 1.0, true))];
    let prism = loft(&sections, &LoftOptions::default()).unwrap();
    // Everything above z = 1.25 taken away, then a slab through the middle.
    let top = block(&Frame::at(at(1.25)), 10.0, 10.0, 5.0).unwrap();
    let options = BooleanOptions::default();
    let cut = boolean(&prism, &top, BooleanOp::Subtract, &options).unwrap();
    assert_eq!(check(&cut), []);
    let volume = mass_properties(&cut).unwrap().volume;
    assert!((volume - 1.25 * area).abs() < 1e-7 * volume, "{volume}");
    let slab = block(&Frame::at(at(1.0)), 10.0, 10.0, 0.5).unwrap();
    let slice = boolean(&prism, &slab, BooleanOp::Intersect, &options).unwrap();
    assert_eq!(check(&slice), []);
    let volume = mass_properties(&slice).unwrap().volume;
    assert!((volume - 0.5 * area).abs() < 1e-7 * volume, "{volume}");
    assert!(tessellate(&slice, &FacetOptions::default())
        .unwrap()
        .is_closed());
}

/// The wall turns no corner going round: its normal is the same from
/// either side of every knot and across where it closes.
#[track_caller]
fn assert_smooth(name: &str, wall: &NurbsSurface) {
    let (round, across) = (wall.u_domain(), wall.v_domain());
    let step = 1e-9 * round.length();
    let (knots, _) = wall.u_knots().distinct();
    for &knot in knots.iter().filter(|&&k| k >= round.low && k < round.high) {
        let before = if knot == round.low { round.high } else { knot };
        for j in 0..=8 {
            let v = across.at(j as f64 / 8.0);
            let (low, high) = (
                wall.normal(before - step, v).unwrap(),
                wall.normal(knot + step, v).unwrap(),
            );
            let turn = low.distance(high);
            assert!(turn < 1e-6, "{name}: turns {turn} at {knot} {v}");
        }
    }
}

#[test]
fn a_circle_between_splines_leaves_no_crease() {
    // Splines with different numbers of control points either side of a
    // circle (Astra's case): with the circle as a quadratic the wall
    // turned by two parts in a thousand at the circle's quarter turns.
    let wavy = |z: f64, count: usize| {
        let around = |i: usize| {
            let t = 2.0 * PI * ((i + count - 1) % count) as f64 / count as f64;
            let r = 2.0 + 0.25 * (3.0 * t).cos();
            at(z) + X * (r * t.cos()) + Y * (r * t.sin())
        };
        let points: Vec<Point3> = (0..count + 3).map(around).collect();
        let knots = (0..count + 7).map(|i| i as f64 - 3.0).collect();
        Curve::Nurbs(NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None).unwrap())
    };
    let sections = [wavy(0.0, 9), circle(at(2.0), Z, X, 2.0), wavy(4.0, 12)];
    let options = LoftOptions {
        parameters: Some(vec![0.0, 1.0, 2.0]),
        ..LoftOptions::default()
    };
    let body = loft(&sections, &options).unwrap();
    assert_eq!(check(&body), []);
    let wall = (body.faces())
        .find_map(
            |face| match body.surface(body.face(face).surface?).def.as_basic()? {
                Surface::Nurbs(spline) => Some(spline.clone()),
                _ => None,
            },
        )
        .unwrap();
    assert_smooth("circle between splines", &wall);
    // The circle is still the wall's own curve half way up.
    let (round, across) = (wall.u_domain(), wall.v_domain());
    assert_eq!(across, Interval::new(0.0, 2.0));
    let half = 1.0;
    for i in 0..60 {
        let p = wall.point(round.at(i as f64 / 60.0), half);
        assert!((p.x.hypot(p.y) - 2.0).abs() < 1e-12 && (p.z - 2.0).abs() < 1e-12);
    }
}

#[test]
fn circles_and_splines_in_one_loft() {
    // A circle, the lobed outline, an ellipse: the wall has to carry the
    // weights of the circle and the knots of the spline at once.
    let sections = [
        circle(at(0.0), Z, Y, 2.5),
        Curve::Nurbs(lobed(at(2.0), 1.0, false)),
        ellipse(at(4.5), -Z, Y, 2.0, 1.5),
    ];
    let body = loft(&sections, &LoftOptions::default()).unwrap();
    let (volume, _) = assert_loft("mixed", &body);
    let wall = (body.faces())
        .find_map(
            |face| match body.surface(body.face(face).surface?).def.as_basic()? {
                Surface::Nurbs(spline) => Some(spline.clone()),
                _ => None,
            },
        )
        .unwrap();
    // Round the sections it has the degree a circle needs for its
    // weights to join smoothly beside the spline's.
    assert_eq!((wall.u_degree(), wall.v_degree()), (4, 2));
    assert!(wall.is_rational());
    assert_smooth("mixed", &wall);
    // The facets enclose what the exact integrals say.
    let fine = FacetOptions::new(1e-4, 0.05);
    let mesh = tessellate(&body, &fine).unwrap();
    assert!(mesh.is_closed());
    assert!(
        (mesh.volume() - volume).abs() < 2e-4 * volume,
        "{} {volume}",
        mesh.volume()
    );
    // Every section is the wall's own curve at its parameter, and the
    // circle and the ellipse were turned to start where the spline
    // starts: on the x axis from their centres, though they were given
    // with their own axes along y.
    let across = wall.v_domain();
    let starts: Vec<Point3> = (wall.v_knots().distinct().0.iter())
        .map(|&v| wall.point(wall.u_domain().low, v))
        .chain([wall.point(wall.u_domain().low, across.high)])
        .collect();
    let first = starts[0];
    assert!(
        first.distance(Point3::new(2.5, 0.0, 0.0)) < 1e-9,
        "{first:?}"
    );
    let last = starts[starts.len() - 1];
    assert!(last.distance(Point3::new(1.5, 0.0, 4.5)) < 1e-9, "{last:?}");
    // Without turning, each starts where it was given.
    let as_given = LoftOptions {
        align: false,
        ..LoftOptions::default()
    };
    let body = loft(&sections, &as_given).unwrap();
    assert_loft("mixed, as given", &body);
}

#[test]
fn lofts_that_cannot_be_made_are_refused() {
    let options = LoftOptions::default();
    let low = circle(at(0.0), Z, X, 1.0);
    let high = circle(at(2.0), Z, X, 1.0);
    assert_eq!(
        loft(std::slice::from_ref(&low), &options).unwrap_err(),
        ModelError::BadProfile("a loft needs two sections or more")
    );
    assert_eq!(
        loft(&[low.clone(), circle(at(0.0), Z, X, 2.0)], &options).unwrap_err(),
        ModelError::BadProfile("the centres of the sections do not advance")
    );
    // A section standing in a plane that the loft runs along.
    assert_eq!(
        loft(&[low.clone(), circle(at(2.0), X, Z, 1.0)], &options).unwrap_err(),
        ModelError::BadProfile("a section is edge on to the way the loft goes")
    );
    // Sections tipped so far that they cross between their centres.
    let tip = Vec3::new(0.9, 0.0, 0.4).normalized().unwrap();
    let tipped = circle(at(1.0), tip, Y, 3.0);
    assert_eq!(
        loft(&[circle(at(0.0), Z, X, 3.0), tipped], &options).unwrap_err(),
        ModelError::BadProfile("the sections fold the wall of the loft over itself")
    );
    // Splines that are open, cornered, or not flat.
    let high_spline = Curve::Nurbs(lobed(at(2.0), 1.0, true));
    let open = NurbsCurve::interpolate(&[at(0.0), at(0.0) + X, at(0.0) + X + Y], 2).unwrap();
    assert_eq!(
        loft(&[Curve::Nurbs(open), high_spline.clone()], &options).unwrap_err(),
        ModelError::BadProfile("a section of a loft is not closed")
    );
    let square = [X, X + Y, Y, Vec3::ZERO, X].map(|p| at(0.0) + p);
    let square = NurbsCurve::interpolate(&square, 1).unwrap();
    assert_eq!(
        loft(&[Curve::Nurbs(square), high_spline.clone()], &options).unwrap_err(),
        ModelError::Unsupported("lofts through spline sections with corners")
    );
    let flat = lobed(at(0.0), 1.0, true);
    let bent: Vec<Point3> = (flat.points().iter().enumerate())
        .map(|(i, &p)| p + Z * (0.05 * ((i % 12) as f64).sin()))
        .collect();
    let bent = NurbsCurve::new(3, flat.knots().clone(), bent, None).unwrap();
    assert_eq!(
        loft(&[Curve::Nurbs(bent), high_spline], &options).unwrap_err(),
        ModelError::Unsupported("lofts through sections that are not flat")
    );
    let line = Curve::Line(openkernel_geom::Line::new(at(0.0), X).unwrap());
    assert!(matches!(
        loft(&[low.clone(), line], &options).unwrap_err(),
        ModelError::Unsupported(_)
    ));
    let zero = LoftOptions {
        degree: 0,
        ..LoftOptions::default()
    };
    assert_eq!(
        loft(&[low.clone(), high.clone()], &zero).unwrap_err(),
        ModelError::BadDimension("loft degree")
    );
    let backwards = LoftOptions {
        parameters: Some(vec![1.0, 0.0]),
        ..LoftOptions::default()
    };
    assert!(matches!(
        loft(&[low, high], &backwards).unwrap_err(),
        ModelError::Geometry(_)
    ));
}

#[test]
fn twisted_ruled_lofts_integrate_area_between_rulings() {
    // Independent trigonometric tensor quadrature (128 and 256 nodes
    // agree within 4e-15 relative). No NURBS parameterisation in the oracle.
    let args = [
        11.630526182671314,
        10.52394544646666,
        12.130013958401161,
        1.380142374410073,
        2.285567673026783,
        5.556799960863351,
    ];
    for unit in [0.001, 1.0] {
        let [a, b, h, r, x, y] = args.map(|v| v * unit);
        let ratio = 0.5 + r / a;
        let theta: f64 = 2.4868660503791444;
        let sections = [
            ellipse(Point3::ZERO, Z, X, a, b),
            ellipse(
                Point3::new(x, y, h),
                Z,
                Vec3::new(theta.cos(), theta.sin(), 0.0),
                a * ratio,
                b * ratio,
            ),
        ];
        let body = loft(
            &sections,
            &LoftOptions {
                align: false,
                ..Default::default()
            },
        )
        .unwrap();
        let mass = mass_properties(&body).unwrap();
        let expected_area = 1192.1517125369737 * unit * unit;
        let expected_volume = PI * a * b * h * (1.0 + ratio * theta.cos() + ratio * ratio) / 3.0;
        assert!(
            (mass.area / expected_area - 1.0).abs() < 1e-10,
            "{} != {expected_area}",
            mass.area
        );
        assert!((mass.volume / expected_volume - 1.0).abs() < 1e-10);
    }
}
