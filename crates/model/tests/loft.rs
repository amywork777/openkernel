//! Solids lofted through circles and ellipses.

use openkernel_geom::{Circle, Curve, Ellipse, Surface};
use openkernel_math::{Point3, Vec3};
use openkernel_model::{loft, mass_properties, tessellate, FacetOptions, LoftOptions, ModelError};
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
