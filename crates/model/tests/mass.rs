//! Mass properties of the primitives match their closed forms.

use openkernel_math::{Frame, Transform, Vec3};
use openkernel_model::{block, cone, cylinder, mass_properties, sphere, torus, MassProperties};
use std::f64::consts::PI;

fn tilted() -> Frame {
    Frame::from_z(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0)).unwrap()
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-10 * a.abs().max(b.abs()).max(1.0)
}

/// The moment of inertia about an axis through the centre of gravity.
fn about(m: &MassProperties, axis: Vec3) -> f64 {
    let a = [axis.x, axis.y, axis.z];
    (0..3)
        .map(|i| (0..3).map(|j| a[i] * m.inertia[i][j] * a[j]).sum::<f64>())
        .sum()
}

/// Checks volume, area, centre and the moments about the frame's axes.
fn assert_mass(
    name: &str,
    m: &MassProperties,
    frame: &Frame,
    volume: f64,
    area: f64,
    height: f64,
    moments: [f64; 3],
) {
    assert!(
        close(m.volume, volume),
        "{name}: volume {} against {volume}",
        m.volume
    );
    assert!(
        close(m.area, area),
        "{name}: area {} against {area}",
        m.area
    );
    let centre = frame.point(0.0, 0.0, height);
    assert!(
        m.centre.distance(centre) < 1e-10,
        "{name}: centre {:?} against {centre:?}",
        m.centre
    );
    for (axis, expected) in [frame.x(), frame.y(), frame.z()].into_iter().zip(moments) {
        let found = about(m, axis);
        assert!(
            close(found, expected),
            "{name}: moment {found} against {expected}"
        );
    }
    // The frame's axes are principal axes of every primitive.
    let cross = |a: Vec3, b: Vec3| {
        let (a, b) = ([a.x, a.y, a.z], [b.x, b.y, b.z]);
        (0..3)
            .map(|i| (0..3).map(|j| a[i] * m.inertia[i][j] * b[j]).sum::<f64>())
            .sum::<f64>()
    };
    assert!(
        cross(frame.x(), frame.z()).abs() < 1e-9 * volume.max(1.0),
        "{name}: products of inertia"
    );
    assert!(
        cross(frame.x(), frame.y()).abs() < 1e-9 * volume.max(1.0),
        "{name}: products of inertia"
    );
}

#[test]
fn primitives_have_their_closed_form_mass_properties() {
    for frame in [Frame::world(), tilted()] {
        let (a, b, c) = (2.0, 3.0, 4.0);
        let m = mass_properties(&block(&frame, a, b, c).unwrap()).unwrap();
        let v = a * b * c;
        assert_mass(
            "block",
            &m,
            &frame,
            v,
            2.0 * (a * b + b * c + c * a),
            c / 2.0,
            [
                v * (b * b + c * c) / 12.0,
                v * (a * a + c * c) / 12.0,
                v * (a * a + b * b) / 12.0,
            ],
        );

        let (r, h) = (1.5, 4.0);
        let m = mass_properties(&cylinder(&frame, r, h).unwrap()).unwrap();
        let v = PI * r * r * h;
        let across = v * (3.0 * r * r + h * h) / 12.0;
        assert_mass(
            "cylinder",
            &m,
            &frame,
            v,
            2.0 * PI * r * (r + h),
            h / 2.0,
            [across, across, v * r * r / 2.0],
        );

        let r = 2.5;
        let m = mass_properties(&sphere(&frame, r).unwrap()).unwrap();
        let v = 4.0 / 3.0 * PI * r.powi(3);
        assert_mass(
            "sphere",
            &m,
            &frame,
            v,
            4.0 * PI * r * r,
            0.0,
            [0.4 * v * r * r; 3],
        );

        let (big, small) = (3.0, 1.0);
        let m = mass_properties(&torus(&frame, big, small).unwrap()).unwrap();
        let v = 2.0 * PI * PI * big * small * small;
        let across = v * (4.0 * big * big + 5.0 * small * small) / 8.0;
        assert_mass(
            "torus",
            &m,
            &frame,
            v,
            4.0 * PI * PI * big * small,
            0.0,
            [across, across, v * (big * big + 0.75 * small * small)],
        );

        // A pointed cone, either way up.
        let (r, h) = (2.0, 3.0);
        let v = PI * r * r * h / 3.0;
        let area = PI * r * (r + r.hypot(h));
        let across = v * (3.0 * r * r / 20.0 + 3.0 * h * h / 80.0);
        let m = mass_properties(&cone(&frame, r, 0.0, h).unwrap()).unwrap();
        assert_mass(
            "cone",
            &m,
            &frame,
            v,
            area,
            h / 4.0,
            [across, across, 0.3 * v * r * r],
        );
        let m = mass_properties(&cone(&frame, 0.0, r, h).unwrap()).unwrap();
        assert_mass(
            "cone on its point",
            &m,
            &frame,
            v,
            area,
            0.75 * h,
            [across, across, 0.3 * v * r * r],
        );

        // A frustum is a big cone less a small one.
        let (r1, r2, h) = (2.0, 1.0, 3.0);
        let m = mass_properties(&cone(&frame, r1, r2, h).unwrap()).unwrap();
        let v = PI * h * (r1 * r1 + r1 * r2 + r2 * r2) / 3.0;
        let area = PI * (r1 * r1 + r2 * r2 + (r1 + r2) * (r1 - r2).hypot(h));
        let height =
            h * (r1 * r1 + 2.0 * r1 * r2 + 3.0 * r2 * r2) / (4.0 * (r1 * r1 + r1 * r2 + r2 * r2));
        let axial = 0.3 * PI * h / 3.0 * (r1.powi(5) - r2.powi(5)) / (r1 - r2);
        assert!(close(m.volume, v) && close(m.area, area), "frustum: {m:?}");
        assert!(m.centre.distance(frame.point(0.0, 0.0, height)) < 1e-10);
        assert!(close(about(&m, frame.z()), axial));
    }
}

#[test]
fn mass_properties_follow_a_transformation() {
    let frame = tilted();
    let mut body = cone(&frame, 2.0, 1.0, 3.0).unwrap();
    let before = mass_properties(&body).unwrap();
    let turn =
        Transform::rotation(Vec3::new(1.0, 0.0, -2.0), Vec3::new(0.3, -1.0, 0.5), 1.1).unwrap();
    let mirror =
        Transform::reflection(Vec3::new(0.0, 1.0, 0.0), Vec3::new(1.0, 1.0, -0.5)).unwrap();
    let grow = Transform::scaling(Vec3::new(0.5, 0.5, 0.0), 2.0).unwrap();
    let all = turn.then(&mirror).then(&grow);
    body.transform(&all);
    let after = mass_properties(&body).unwrap();
    assert!(close(after.volume, before.volume * 8.0));
    assert!(close(after.area, before.area * 4.0));
    assert!(after.centre.distance(all.point(before.centre)) < 1e-9);
    // Inertia scales with the fifth power of length and turns with the body.
    let axis = Vec3::new(0.2, 0.5, -0.4).normalized().unwrap();
    assert!(close(
        about(&after, all.direction(axis)),
        about(&before, axis) * 32.0
    ));
}

#[test]
fn a_sheet_has_area_and_no_volume() {
    let mut body = block(&Frame::world(), 2.0, 2.0, 2.0).unwrap();
    body.set_kind(openkernel_topo::BodyKind::General);
    let m = mass_properties(&body).unwrap();
    assert_eq!(m.volume, 0.0);
    assert!(close(m.area, 24.0));
    assert!(m.centre.distance(Vec3::new(0.0, 0.0, 1.0)) < 1e-12);
}
