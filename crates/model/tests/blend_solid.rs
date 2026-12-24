//! A blend hands back a solid or nothing.
//!
//! A plate whose outline is six round lobes and six hollows between them,
//! each running on tangent into the next. Where a lobe's wall meets a
//! hollow's, the round of one touches the wall of the other at one point.
//! The Boolean that cuts the tool away does not yet get that right and
//! leaves pieces of the plate's top standing as sheets, so the blend is to
//! be refused: what it must not do is hand such a body back.

use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{blend_edges, cylinder, extrude, mass_properties, subtract, unite, Profile};
use openkernel_topo::{check, Body, BodyKind, EdgeId};

fn lobed_plate() -> Body {
    let far = 20.0 * 3f64.sqrt() + 6.0 * 29f64.sqrt();
    let at = |r: f64, degrees: f64| {
        let t = degrees.to_radians();
        Point3::new(r * t.cos(), r * t.sin(), 0.0)
    };
    // The outline's arcs meet on the lines between neighbouring centres, so
    // the polygon of all twelve centres, less the hollows' discs, with the
    // lobes' discs, is the plan.
    let points: Vec<Point3> = (0..12)
        .map(|k| at(if k % 2 == 1 { far } else { 40.0 }, 30.0 * k as f64))
        .collect();
    let mut plate = extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 12.0).unwrap();
    for k in 0..6 {
        let centre = at(far, 60.0 * k as f64 + 30.0) - Vec3::Z;
        plate = subtract(&plate, &cylinder(&Frame::at(centre), 30.0, 14.0).unwrap()).unwrap();
    }
    for k in 0..6 {
        let centre = at(40.0, 60.0 * k as f64);
        plate = unite(&plate, &cylinder(&Frame::at(centre), 8.0, 12.0).unwrap()).unwrap();
    }
    plate
}

#[test]
fn the_rims_of_a_lobed_plate_come_back_solid_or_not_at_all() {
    let plate = lobed_plate();
    assert_eq!(plate.kind(), BodyKind::Solid);
    let rims: Vec<EdgeId> = (plate.edges())
        .filter(|&e| {
            let Some(ends) = plate.edge_ends(e) else {
                return false;
            };
            let [a, b] = ends.map(|v| plate.position(v).z);
            (a - b).abs() < 1e-9 && (a.abs() < 1e-9 || (a - 12.0).abs() < 1e-9)
        })
        .collect();
    assert_eq!(rims.len(), 24);
    for chosen in [&rims[..], &rims[..1]] {
        let Ok(rounded) = blend_edges(&plate, chosen, 1.0) else {
            continue;
        };
        assert_eq!(rounded.kind(), BodyKind::Solid);
        assert_eq!(check(&rounded), []);
        if chosen.len() == 24 {
            // Both rims rounded, by Pappus (brep-bench, lobed-plate-rims).
            let found = mass_properties(&rounded).unwrap();
            assert!((found.volume - 65332.05185747239).abs() < 1e-6 * 65332.0);
            assert!((found.area - 14285.36218203638).abs() < 1e-6 * 14285.0);
        }
    }
}
