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

#[test]
fn explicit_vertex_precision_adds_an_edge_trim() {
    let mut b = Body::new(BodyKind::Wire);
    let shell = b.add_shell(b.exterior());
    let p = b.add_point(Vec3::X);
    let start = b.add_vertex(p);
    b.set_acorn_vertex(shell, Some(start));
    b.set_vertex_tolerance(start, Some(0.00025)).unwrap();
    let text = write_text(&[&b], &Default::default()).unwrap();
    let copy = read_text(&text).unwrap().remove(0);
    assert_eq!(
        copy.vertex(copy.vertices().next().unwrap()).tolerance,
        Some(0.00025)
    );
    assert!(read_text(&text.replace("2.5e-4", "-2.5e-4")).is_err());
    b.set_acorn_vertex(shell, None);
    let p = b.add_point(Vec3::Y);
    let end = b.add_vertex(p);
    let line = b.add_curve(Line::through(Vec3::X, Vec3::Y).unwrap(), Sense::Positive);
    let edge = b.add_edge(Some([start, end]), Some(line));
    b.add_wire_edge(shell, edge);
    let text = write_text(&[&b], &Default::default()).unwrap();
    assert!(text.contains("133 "));
    trip(&b);
}

#[test]
fn mixed_dimension_general_body() {
    let mut b = openkernel_model::sphere(&openkernel_math::Frame::world(), 1.).unwrap();
    b.set_kind(BodyKind::General);
    let s = b.add_shell(b.exterior());
    let ends = [Vec3::X * 2., Vec3::X * 3.].map(|v| {
        let p = b.add_point(v);
        b.add_vertex(p)
    });
    let c = b.add_curve(Line::new(Vec3::ZERO, Vec3::X).unwrap(), Sense::Positive);
    let e = b.add_edge(Some(ends), Some(c));
    b.add_wire_edge(s, e);
    let acorn = b.add_shell(b.exterior());
    let p = b.add_point(Vec3::Y * 4.);
    let v = b.add_vertex(p);
    b.set_acorn_vertex(acorn, Some(v));
    trip(&b);
}

#[test]
fn radial_order_survives_a_three_page_edge() {
    use Sense::{Negative as N, Positive as P};
    for signs in [[P, P, N], [P, P, P], [N, N, N]] {
        let mut b = Body::new(BodyKind::General);
        let s = b.add_shell(b.exterior());
        let ends = [Vec3::ZERO, Vec3::Z].map(|v| {
            let point = b.add_point(v);
            b.add_vertex(point)
        });
        let line = b.add_curve(Line::new(Vec3::ZERO, Vec3::Z).unwrap(), P);
        let spine = b.add_edge(Some(ends), Some(line));
        for (sign, radial) in signs.into_iter().zip([Vec3::X, -Vec3::X, Vec3::Y]) {
            let [start, end] = if sign == P { ends } else { [ends[1], ends[0]] };
            let normal = Vec3::Z.cross(radial) * sign.sign();
            let plane = b.add_surface(Plane::new(Vec3::ZERO, normal, radial).unwrap(), P);
            let f = b.add_face(Some(plane), P, s, s);
            let p = b.add_point(radial);
            let tip = b.add_vertex(p);
            let [u, v] = [[end, tip], [tip, start]].map(|vs| {
                let [a, z] = vs.map(|id| b.position(id));
                let c = b.add_curve(Line::through(a, z).unwrap(), P);
                b.add_edge(Some(vs), Some(c))
            });
            b.add_loop(f, &[(spine, sign), (u, P), (v, P)]).unwrap();
        }
        let mut order = b.edge(spine).fins.clone();
        order.swap(1, 2);
        b.set_edge_fin_order(spine, &order).unwrap();
        trip(&b);
    }
}

#[test]
fn general_edges_reject_broken_radial_order() {
    let file =
        include_str!("corpus/block.x_t").replace("1e-8 0 0 0 1 0 1 1 5", "1e-8 0 0 0 1 0 6 1 0");
    let b = read_text(&file).unwrap().remove(0);
    assert_eq!(b.kind(), BodyKind::General);
    for (a, b) in [
        ("51 90 24 0", "51 70 24 0"),
        ("48 70 24 0", "48 90 24 0"),
        ("48 70 24 0", "48 71 24 0"),
        ("51 90 24 0", "51 90 25 0"),
        ("93 48 70 24 0 0 -", "93 48 70 24 0 0 +"),
    ] {
        let bad = file.replace(a, b);
        assert_ne!(file, bad);
        assert!(read_text(&bad).is_err(), "{a}");
    }
}
