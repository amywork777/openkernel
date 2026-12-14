use openkernel_geom::{Circle, Curve, Line, Plane, Surface};
use openkernel_math::Vec3;
use openkernel_topo::{compare, Body, BodyKind, Sense};
use openkernel_xt::{read_text, write_text};

fn trip(b: &Body) {
    let file = write_text(&[b], &Default::default()).unwrap();
    let copy = &read_text(&file).unwrap()[0];
    compare(b, copy).unwrap();
    assert_eq!(copy.census(), b.census());
}
#[test]
fn acorn_and_wire() {
    let mut b = Body::new(BodyKind::Wire);
    let s = b.add_shell(b.exterior());
    let p = b.add_point(Vec3::Y);
    let a = b.add_vertex(p);
    b.set_acorn_vertex(s, Some(a));
    trip(&b);
    b.set_acorn_vertex(s, None);
    let p = b.add_point(Vec3::X);
    let z = b.add_vertex(p);
    let line = Line::through(Vec3::Y, Vec3::X).unwrap();
    let c = b.add_curve(Curve::Line(line), Sense::Positive);
    let e = b.add_edge(Some([a, z]), Some(c));
    b.add_wire_edge(s, e);
    trip(&b);
}

#[test]
fn circular_sheet_boundary_and_isolated_vertex() {
    for sense in [Sense::Positive, Sense::Negative] {
        let mut b = Body::new(BodyKind::Sheet);
        let s = b.add_shell(b.exterior());
        let plane = Plane::new(Vec3::ZERO, Vec3::Z, Vec3::X).unwrap();
        let p = b.add_surface(Surface::Plane(plane), Sense::Positive);
        let f = b.add_face(Some(p), Sense::Positive, s, s);
        let circle = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 1.).unwrap();
        let c = b.add_curve(Curve::Circle(circle), sense);
        let e = b.add_edge(None, Some(c));
        b.add_loop(f, &[(e, sense)]).unwrap();
        trip(&b);
        let p = b.add_point(Vec3::ZERO);
        let v = b.add_vertex(p);
        b.add_vertex_loop(f, v);
        trip(&b);
    }
}
