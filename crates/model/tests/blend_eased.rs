//! Rounds whose radius changes along a run of edges.
//!
//! A pocket's floor can be rounded wider than the pocket's own corners
//! only if the round is eased down to their radius before it reaches them:
//! along each side the radius falls evenly to the corner's, and the ball
//! turns in place there. Every section square to a side is still an arc of
//! a circle that touches the floor and the wall, so what is added along a
//! side and what it shows are had from the radius alone.

use openkernel_geom::Curve;
use openkernel_math::{Frame, Point3, Transform, Vec3};
use openkernel_model::{
    blend_edges, blend_tapered_chain, block, cylinder, mass_properties, subtract, tessellate,
    BlendError, FacetOptions,
};
use openkernel_topo::{check, Body, EdgeId};
use std::f64::consts::PI;

/// A block standing on the plane z = `z0`, its middle at (`x0`, `y0`).
fn slab(x0: f64, y0: f64, x: f64, y: f64, z: f64, z0: f64) -> Body {
    block(&Frame::at(Point3::new(x0, y0, z0)), x, y, z).unwrap()
}

/// The edges that run upright.
fn uprights(body: &Body) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let [a, b] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            (a.z - b.z).abs() > 1e-9
        })
        .collect()
}

/// The edges lying in the plane z = `z` that are not on the outside of a
/// block `x` by `y` about the z axis.
fn rim_at(body: &Body, z: f64, x: f64, y: f64) -> Vec<EdgeId> {
    (body.edges())
        .filter(|&e| {
            let Some(ends) = body.edge_ends(e) else {
                return false;
            };
            ends.iter().all(|&v| {
                let p = body.position(v);
                (p.z - z).abs() < 1e-9 && p.x.abs() < 0.5 * x - 1e-6 && p.y.abs() < 0.5 * y - 1e-6
            })
        })
        .collect()
}

fn straight(body: &Body, edge: EdgeId) -> bool {
    matches!(body.edge_curve(edge), Some((Curve::Line(_), _)))
}

/// Each edge of a rim with the radius `corner` at its ends and round its
/// arcs, and `middle` half way along its straight edges.
fn eased(body: &Body, rim: &[EdgeId], corner: f64, middle: f64) -> Vec<(EdgeId, Vec<(f64, f64)>)> {
    (rim.iter())
        .map(|&edge| {
            let places = if straight(body, edge) {
                vec![(0.0, corner), (0.5, middle), (1.0, corner)]
            } else {
                vec![(0.0, corner), (1.0, corner)]
            };
            (edge, places)
        })
        .collect()
}

fn assert_mass(name: &str, body: &Body, volume: f64, area: f64) {
    assert_eq!(check(body), [], "{name}");
    let found = mass_properties(body).unwrap();
    assert!(
        (found.volume - volume).abs() <= 1e-9 * volume,
        "{name}: volume {} for {volume}",
        found.volume
    );
    assert!(
        (found.area - area).abs() <= 1e-9 * area,
        "{name}: area {} for {area}",
        found.area
    );
    let mesh = tessellate(body, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed(), "{name}: the facets do not close");
}

/// Simpson's rule over `[a, b]`.
fn integral(a: f64, b: f64, f: impl Fn(f64) -> f64) -> f64 {
    let n = 4096;
    let h = (b - a) / n as f64;
    let sum: f64 = (0..=n)
        .map(|i| {
            let weight = if i == 0 || i == n {
                1.0
            } else if i % 2 == 1 {
                4.0
            } else {
                2.0
            };
            weight * f(a + h * i as f64)
        })
        .sum();
    sum * h / 3.0
}

/// What a quarter round shows for each unit of its length and radius where
/// its radius changes by `k` for each unit along it: a point of it at the
/// angle t round the section is carried along the cone's ruling, which
/// leans out of the section by k (1 - sin t - cos t) there.
fn lean(k: f64) -> f64 {
    integral(0.0, PI / 2.0, |t| {
        (1.0 + (k * (1.0 - t.sin() - t.cos())).powi(2)).sqrt()
    })
}

/// A block `x` square and `z` high with a pocket `2 a` square in its top
/// that leaves a floor 6 thick, the pocket's corners rounded to `rho`.
fn sunk(x: f64, z: f64, a: f64, rho: f64) -> Body {
    let tool = slab(0.0, 0.0, 2.0 * a, 2.0 * a, z - 4.0, 6.0);
    let tool = blend_edges(&tool, &uprights(&tool), rho).unwrap();
    subtract(&slab(0.0, 0.0, x, x, z, 0.0), &tool).unwrap()
}

/// Such a block 16 high, its pocket 10 deep.
fn pocketed(x: f64, a: f64, rho: f64) -> Body {
    sunk(x, 16.0, a, rho)
}

/// What such a block `z` high holds and shows once the rim of the pocket's
/// floor is rounded to `rho` at the corners and `wide` at the middle of
/// each side.
fn eased_sunk(x: f64, z: f64, a: f64, rho: f64, wide: f64) -> (f64, f64) {
    let h = z - 6.0;
    let half = a - rho;
    let plan = 4.0 * a * a - (4.0 - PI) * rho * rho;
    let quarter = 1.0 - PI / 4.0;
    let volume = x * x * z - plan * h
        + quarter * 8.0 * half * (rho * rho + rho * wide + wide * wide) / 3.0
        + PI * rho.powi(3) / 3.0;
    // The radius summed along the sides: the strip the round takes from
    // the walls, and again from the floor.
    let strip = 4.0 * half * (rho + wide);
    let area = 2.0 * x * x + 4.0 * x * z + (8.0 * half + 2.0 * PI * rho) * h
        - 2.0 * strip
        - PI * rho * rho
        + strip * lean((wide - rho) / half);
    (volume, area)
}

fn eased_pocket(x: f64, a: f64, rho: f64, wide: f64) -> (f64, f64) {
    eased_sunk(x, 16.0, a, rho, wide)
}

#[test]
fn a_pocket_floor_rounded_wider_than_its_corners_and_eased_through_them() {
    let body = pocketed(80.0, 25.0, 4.0);
    let rim = rim_at(&body, 6.0, 80.0, 80.0);
    assert_eq!(rim.len(), 8);
    let rounded = blend_tapered_chain(&body, &eased(&body, &rim, 4.0, 6.0)).unwrap();
    let (volume, area) = eased_pocket(80.0, 25.0, 4.0, 6.0);
    // The case as brep-bench states it: 82296 - 3608 pi / 3, and
    // 17920 + 64 pi + 840 I.
    assert!((volume - (82296.0 - 3608.0 * PI / 3.0)).abs() < 1e-9);
    assert!((lean(2.0 / 21.0) - 1.571438280885978).abs() < 1e-12);
    assert!((area - (17920.0 + 64.0 * PI + 840.0 * lean(2.0 / 21.0))).abs() < 1e-9);
    assert_mass("eased pocket", &rounded, volume, area);
    // Each side's round has a crease across its middle, and each corner
    // is an eighth of a ball. The floor and the eight walls are still there.
    assert_eq!(rounded.faces().count(), body.faces().count() + 12);
}

#[test]
fn at_other_sizes_and_any_way_up() {
    let turn = Transform::rotation(Point3::new(0.3, -1.1, 0.7), Vec3::new(1.0, -2.0, 0.5), 0.83)
        .unwrap()
        .then(&Transform::translation(Vec3::new(-17.0, 4.5, 9.25)));
    // The last in a pocket 40 deep, where there is wall enough for it.
    for (z, rho, wide) in [
        (16.0, 4.0, 6.0),
        (16.0, 2.0, 5.0),
        (16.0, 3.0, 3.5),
        (16.0, 5.0, 2.0),
        (46.0, 4.0, 20.0),
    ] {
        let body = sunk(80.0, z, 25.0, rho);
        let rim = rim_at(&body, 6.0, 80.0, 80.0);
        let (volume, area) = eased_sunk(80.0, z, 25.0, rho, wide);
        let laws = eased(&body, &rim, rho, wide);
        let rounded = blend_tapered_chain(&body, &laws).unwrap();
        assert_mass(&format!("upright, {rho} to {wide}"), &rounded, volume, area);
        let mut turned = body.clone();
        turned.transform(&turn);
        let rounded = blend_tapered_chain(&turned, &laws).unwrap();
        assert_mass(&format!("turned, {rho} to {wide}"), &rounded, volume, area);
    }
}

/// The radius squared, and the radius, summed along an edge of length
/// `length` whose radius is given at places along it.
fn sums(length: f64, places: &[(f64, f64)]) -> (f64, f64) {
    (places.windows(2)).fold((0.0, 0.0), |(squares, radii), pair| {
        let ((from, a), (to, b)) = (pair[0], pair[1]);
        let run = length * (to - from);
        (
            squares + run * (a * a + a * b + b * b) / 3.0,
            radii + run * (a + b) / 2.0,
        )
    })
}

/// What the round along such an edge shows.
fn shown(length: f64, places: &[(f64, f64)]) -> f64 {
    (places.windows(2))
        .map(|pair| {
            let ((from, a), (to, b)) = (pair[0], pair[1]);
            let run = length * (to - from);
            run * (a + b) / 2.0 * lean((b - a) / run)
        })
        .sum()
}

#[test]
fn one_edge_of_a_block_with_a_radius_given_at_places_along_it() {
    let body = slab(0.0, 0.0, 10.0, 10.0, 10.0, 0.0);
    let quarter = 1.0 - PI / 4.0;
    for places in [
        vec![(0.0, 1.0), (0.4, 2.0), (1.0, 1.5)],
        vec![(0.0, 2.0), (0.25, 2.0), (0.75, 0.5), (1.0, 0.5)],
        vec![(0.0, 1.0), (1.0, 3.0)],
    ] {
        for edge in uprights(&body) {
            let rounded = blend_tapered_chain(&body, &[(edge, places.clone())]).unwrap();
            let (squares, radii) = sums(10.0, &places);
            let (first, last) = (places[0].1, places[places.len() - 1].1);
            let volume = 1000.0 - quarter * squares;
            let area = 600.0 - 2.0 * radii + shown(10.0, &places)
                - quarter * (first * first + last * last);
            assert_mass(&format!("{places:?}"), &rounded, volume, area);
        }
    }
}

#[test]
fn the_inside_edge_of_an_l_filled_with_a_radius_that_rises_and_falls() {
    // An L 20 by 20 and 12 high, its inside corner along the z axis.
    let body = subtract(
        &slab(0.0, 0.0, 20.0, 20.0, 12.0, 0.0),
        &slab(5.0, 5.0, 10.0, 10.0, 14.0, -1.0),
    )
    .unwrap();
    let inside: Vec<EdgeId> = (uprights(&body).into_iter())
        .filter(|&e| {
            let [a, _] = body.edge_ends(e).unwrap().map(|v| body.position(v));
            a.x.abs() < 1e-9 && a.y.abs() < 1e-9
        })
        .collect();
    assert_eq!(inside.len(), 1);
    let places = vec![(0.0, 1.0), (0.5, 3.0), (1.0, 2.0)];
    let rounded = blend_tapered_chain(&body, &[(inside[0], places.clone())]).unwrap();
    let quarter = 1.0 - PI / 4.0;
    let (squares, radii) = sums(12.0, &places);
    let volume = 300.0 * 12.0 + quarter * squares;
    let area =
        2.0 * 300.0 + 80.0 * 12.0 - 2.0 * radii + shown(12.0, &places) + quarter * (1.0 + 4.0);
    assert_mass("L", &rounded, volume, area);
}

#[test]
fn the_top_of_a_boss_with_rounded_corners_eased_round_them() {
    // A boss 30 by 20 and 12 high with its corners rounded to 5, its top
    // rim rounded to 1 round the corners and 3 at the middle of each side.
    let (rho, corner, wide) = (5.0, 1.0, 3.0);
    let body = slab(0.0, 0.0, 30.0, 20.0, 12.0, 0.0);
    let body = blend_edges(&body, &uprights(&body), rho).unwrap();
    let rim = rim_at(&body, 12.0, 40.0, 40.0);
    assert_eq!(rim.len(), 8);
    let rounded = blend_tapered_chain(&body, &eased(&body, &rim, corner, wide)).unwrap();
    let quarter = 1.0 - PI / 4.0;
    let plan = 600.0 - (4.0 - PI) * rho * rho;
    let sides = 4.0 * (10.0 + 5.0) * (corner * corner + corner * wide + wide * wide) / 3.0;
    // Round the corners the section is turned about the corner's axis: what
    // it holds, by where its middle is.
    let turned =
        2.0 * PI * (rho * quarter * corner * corner - corner.powi(3) * (5.0 / 6.0 - PI / 4.0));
    let volume = plan * 12.0 - quarter * sides - turned;
    assert_eq!(check(&rounded), []);
    let found = mass_properties(&rounded).unwrap();
    assert!(
        (found.volume - volume).abs() <= 1e-9 * volume,
        "volume {} for {volume}",
        found.volume
    );
    let mesh = tessellate(&rounded, &FacetOptions::default()).unwrap();
    assert!(mesh.is_closed());
    assert_eq!(rounded.faces().count(), body.faces().count() + 12);
}

#[test]
fn what_is_not_such_a_run_is_refused() {
    let body = pocketed(80.0, 25.0, 4.0);
    let rim = rim_at(&body, 6.0, 80.0, 80.0);
    let unsupported = |laws: &[(EdgeId, Vec<(f64, f64)>)]| {
        matches!(
            blend_tapered_chain(&body, laws),
            Err(BlendError::Unsupported(..))
        )
    };
    // A corner wider than the one beside it.
    let mut laws = eased(&body, &rim, 4.0, 6.0);
    let arc = (laws.iter())
        .position(|(e, _)| !straight(&body, *e))
        .unwrap();
    laws[arc].1 = vec![(0.0, 3.0), (1.0, 3.0)];
    assert!(unsupported(&laws));
    // A radius that changes round a corner.
    laws[arc].1 = vec![(0.0, 4.0), (0.5, 3.0), (1.0, 4.0)];
    assert!(unsupported(&laws));
    // Places out of order, or short of the ends, and radii of no size.
    for places in [
        vec![(0.0, 4.0), (0.6, 5.0), (0.5, 6.0), (1.0, 4.0)],
        vec![(0.1, 4.0), (1.0, 4.0)],
        vec![(0.0, 4.0), (0.9, 4.0)],
        vec![(0.0, 4.0)],
        vec![(0.0, 4.0), (1.0, 0.0)],
        vec![(0.0, 4.0), (1.0, f64::NAN)],
    ] {
        let mut laws = eased(&body, &rim, 4.0, 6.0);
        laws[0].1 = places;
        assert_eq!(
            blend_tapered_chain(&body, &laws).unwrap_err(),
            BlendError::BadRadius
        );
    }
    // A round wider at the middle of each side than the walls are high.
    for wide in [10.5, 12.0, 26.0] {
        let wide = blend_tapered_chain(&body, &eased(&body, &rim, 4.0, wide));
        assert!(wide.is_err(), "{:?}", wide.map(|_| ()));
    }
    // And, where the walls are high enough, one so wide there that it
    // would reach into the rounds of the sides next to it, and of the
    // side across from it.
    let deep = sunk(80.0, 76.0, 25.0, 4.0);
    let floor = rim_at(&deep, 6.0, 80.0, 80.0);
    for wide in [26.0, 30.0, 60.0] {
        let wide = blend_tapered_chain(&deep, &eased(&deep, &floor, 4.0, wide));
        assert!(wide.is_err(), "{:?}", wide.map(|_| ()));
    }
    // Two edges of a block whose rounds would reach into each other
    // across the face between them, each with room enough by itself.
    let block = slab(0.0, 0.0, 10.0, 10.0, 10.0, 0.0);
    let pair: Vec<EdgeId> = (uprights(&block).into_iter())
        .filter(|&e| block.position(block.edge_ends(e).unwrap()[0]).x > 4.9)
        .collect();
    assert_eq!(pair.len(), 2);
    let places = |middle: f64| vec![(0.0, 1.0), (0.5, middle), (1.0, 1.0)];
    let alone = blend_tapered_chain(&block, &[(pair[0], places(6.0))]).unwrap();
    assert_eq!(check(&alone), []);
    let both = |middle: f64| {
        blend_tapered_chain(
            &block,
            &[(pair[0], places(middle)), (pair[1], places(middle))],
        )
    };
    assert_eq!(check(&both(4.5).unwrap()), []);
    assert!(matches!(both(5.2), Err(BlendError::TooLarge(_))));
    assert!(both(6.0).is_err());
    // But a round runs on across the mouth of a pocket in one of its
    // faces, as a round of one radius does.
    let holed = subtract(&block, &slab(4.5, 3.0, 2.0, 1.0, 2.0, 4.0)).unwrap();
    let corner: Vec<EdgeId> = (uprights(&holed).into_iter())
        .filter(|&e| {
            let ends = holed.edge_ends(e).unwrap().map(|v| holed.position(v));
            (ends.iter()).all(|p| p.x > 4.9 && p.y > 4.9) && (ends[0].z - ends[1].z).abs() > 9.9
        })
        .collect();
    assert_eq!(corner.len(), 1);
    let across = blend_tapered_chain(&holed, &[(corner[0], places(2.0))]).unwrap();
    assert_eq!(check(&across), []);
    let quarter = 1.0 - PI / 4.0;
    let (squares, _) = sums(10.0, &places(2.0));
    // The pocket is 1.5 deep, 1 wide and 2 high, less what the round had
    // of it already: nothing, for the round is cut from the block first.
    let whole = 1000.0 - quarter * squares;
    let found = mass_properties(&across).unwrap().volume;
    assert!(
        found < whole - 1.0 && found > whole - 3.0,
        "{found} of {whole}"
    );
    // The rim of a cylinder is one whole circle.
    let post = cylinder(&Frame::world(), 5.0, 10.0).unwrap();
    let ring = post.edges().next().unwrap();
    let whole = blend_tapered_chain(&post, &[(ring, vec![(0.0, 1.0), (1.0, 1.0)])]);
    assert!(matches!(whole, Err(BlendError::Unsupported(..))));
    // And nothing is changed by any of that.
    assert_eq!(check(&body), []);
}
