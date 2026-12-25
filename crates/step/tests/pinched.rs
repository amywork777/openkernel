//! Solids pinched at a point, written as manifold solids.

use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, copy_under, cylinder, mass_properties, subtract, torus, unite};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, BodyKind};

#[test]
fn a_groove_that_closes_to_a_point_is_written_with_a_vertex_for_each_side() {
    let rod = cylinder(&Frame::world(), 0.036, 0.046).unwrap();
    let ring = torus(&Frame::at(Vec3::new(0.046, 0.0, 0.023)), 0.0125, 0.0025).unwrap();
    let body = subtract(&rod, &ring).unwrap();
    assert_eq!(body.kind(), BodyKind::General);
    let text = write_text(&body, Schema::Ap242).unwrap();
    assert_eq!(text.matches("MANIFOLD_SOLID_BREP(").count(), 1);
    let back = read_text(&text).unwrap().remove(0);
    assert_eq!(check(&back), vec![]);
    assert_eq!(back.kind(), BodyKind::Solid);
    assert_eq!(back.faces().count(), body.faces().count());
    // The two rims of the groove pass through the point. Each now runs from
    // the vertex on one side of it to the one on the other, in two parts.
    assert_eq!(body.vertices().count(), 1);
    assert_eq!(back.vertices().count(), 4);
    assert_eq!(back.edges().count(), body.edges().count() + 2);
    let volume = |b| mass_properties(b).unwrap().volume;
    assert!((volume(&back) - volume(&body)).abs() < 1e-6 * volume(&body));
}

#[test]
fn blocks_that_touch_along_an_edge_or_at_a_corner_are_still_refused() {
    let one = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    for aside in [Vec3::new(1.0, 1.0, 0.0), Vec3::new(1.0, 1.0, 1.0)] {
        let other = copy_under(&one, &openkernel_math::Transform::translation(aside));
        let body = unite(&one, &other).unwrap();
        assert_eq!(body.kind(), BodyKind::General);
        assert!(write_text(&body, Schema::Ap242).is_err());
    }
}
