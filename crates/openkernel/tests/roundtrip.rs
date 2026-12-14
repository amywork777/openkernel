//! Milestone 1 acceptance: every primitive survives a trip through XT text.

use openkernel::geom::Surface;
use openkernel::math::{Frame, Vec3};
use openkernel::model::{block, cone, cylinder, sphere, torus};
use openkernel::topo::{check, compare, compare_with, Body};
use openkernel::xt::{read_text, write_text, WriteOptions};

fn frames() -> [Frame; 2] {
    [
        Frame::world(),
        Frame::from_z(Vec3::new(12.5, -7.25, 3.0), Vec3::new(1.0, -2.0, 0.5)).unwrap(),
    ]
}

fn primitives(frame: &Frame) -> Vec<(&'static str, Body)> {
    vec![
        ("sphere", sphere(frame, 2.5).unwrap()),
        ("cylinder", cylinder(frame, 1.5, 4.0).unwrap()),
        ("block", block(frame, 2.0, 3.0, 4.0).unwrap()),
        ("frustum", cone(frame, 2.0, 1.0, 3.0).unwrap()),
        ("cone", cone(frame, 0.0, 2.0, 3.0).unwrap()),
        ("torus", torus(frame, 3.0, 1.0).unwrap()),
    ]
}

fn through_xt(body: &Body) -> (String, Body) {
    let text = write_text(&[body], &WriteOptions::default()).expect("a valid solid can be written");
    let mut read = read_text(&text).expect("what was written can be read");
    assert_eq!(read.len(), 1, "one part in, one part out");
    (text, read.remove(0))
}

#[test]
fn primitives_round_trip_through_xt_text() {
    for frame in frames() {
        for (name, body) in primitives(&frame) {
            assert_eq!(check(&body), [], "{name} is valid before writing");
            let (text, read) = through_xt(&body);
            assert_eq!(check(&read), [], "{name} is valid after reading");
            assert_eq!(
                read.census(),
                body.census(),
                "{name} has the same entity counts"
            );
            assert_eq!(read.highest_node_id(), body.highest_node_id());
            if let Err(difference) = compare(&body, &read) {
                panic!("{name} changed in transit: {difference}\n{text}");
            }
        }
    }
}

#[test]
fn a_second_trip_changes_nothing() {
    // Writing what was read must give the same model again, to the last bit:
    // any drift in the text encoding of reals would show up here.
    for frame in frames() {
        for (name, body) in primitives(&frame) {
            let (first_text, once) = through_xt(&body);
            let (second_text, twice) = through_xt(&once);
            assert_eq!(compare_with(&once, &twice, 0.0), Ok(()), "{name}");
            assert_eq!(
                first_text, second_text,
                "{name} is written the same way each time"
            );
        }
    }
}

#[test]
fn files_have_the_xt_header_and_schema() {
    let (text, _) = through_xt(&sphere(&Frame::world(), 1.0).unwrap());
    assert!(text.starts_with("**ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz"));
    assert!(
        text.contains("SCH_1200000_12006"),
        "the schema the reference tells writers to use"
    );
    assert!(text.contains("**END_OF_HEADER"));
}

#[test]
fn geometry_and_orientation_survive_exactly() {
    let frame = frames()[1];
    let body = sphere(&frame, 2.5).unwrap();
    let (_, read) = through_xt(&body);
    let face = read.faces().next().unwrap();
    let Some(Surface::Sphere(s)) = read
        .surface(read.face(face).surface.unwrap())
        .def
        .as_basic()
    else {
        panic!("the face still lies on a sphere");
    };
    assert_eq!(
        (s.centre, s.radius, s.axis, s.x_axis),
        (frame.origin(), 2.5, frame.z(), frame.x())
    );
    // The normal still points away from the centre, out of the material.
    let outward = (Surface::Sphere(*s).point(1.0, 0.5) - frame.origin()) / 2.5;
    assert!(read.face_normal(face, 1.0, 0.5).unwrap().distance(outward) < 1e-15);
    assert_eq!((read.res_size(), read.res_linear()), (1000.0, 1e-8));
}

#[test]
fn an_invalid_body_is_not_written() {
    let mut body = block(&Frame::world(), 1.0, 1.0, 1.0).unwrap();
    let vertex = body.vertices().next().unwrap();
    body.set_point_position(body.vertex(vertex).point, Vec3::new(0.1, 0.2, 0.3));
    assert!(write_text(&[&body], &WriteOptions::default()).is_err());
}

#[test]
fn damaged_text_is_refused_not_misread() {
    let (text, _) = through_xt(&cylinder(&Frame::world(), 1.0, 2.0).unwrap());
    assert!(read_text("").is_err());
    assert!(read_text(&text[..text.len() / 2]).is_err(), "truncated");
    assert!(
        read_text(&text.replace("SCH_1200000_12006", "SCH_9900000_99000")).is_err(),
        "unknown schema"
    );
}
