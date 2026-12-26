//! Circular cuts should stay latitudes on their exported sphere.
use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{mass_properties, sphere, split_by_plane};
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::{check, compare};

#[test]
fn oblique_spherical_caps_and_polar_halves() {
    let centre = Vec3::new(0.003, -0.004, 0.005);
    let blank = sphere(&Frame::at(centre), 0.02).unwrap();
    for (axis, d) in [(Vec3::new(1., 2., 2.) / 3., 0.01), (Vec3::Y, 0.)] {
        let split = split_by_plane(&blank, centre + d * axis, axis).unwrap();
        for body in [split.above.unwrap(), split.below.unwrap()] {
            let xt = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
            let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
            compare(&body, &copy).unwrap();
            let before = mass_properties(&body).unwrap();
            for schema in [Schema::Ap203, Schema::Ap214] {
                let file = write_text(&copy, schema).unwrap();
                let back = read_text(&file).unwrap().remove(0);
                let c = back.census();
                assert_eq!((c.faces, c.edges, c.vertices), (2, 1, 0));
                assert_eq!(check(&back), []);
                let s = back
                    .faces()
                    .find_map(
                        |f| match back.surface(back.face(f).surface?).def.as_basic()? {
                            Surface::Sphere(s) => Some(s),
                            _ => None,
                        },
                    )
                    .unwrap();
                assert!(s.axis.cross(axis).norm() < 1e-12);
                assert!(s.centre.distance(centre) < 1e-12);
                let after = mass_properties(&back).unwrap();
                assert!((before.volume / after.volume - 1.).abs() < 1e-8);
                assert!((before.area / after.area - 1.).abs() < 1e-8);
                assert!(before.centre.distance(after.centre) < 1e-8);
            }
        }
    }
}

#[test]
fn spherical_band_on_either_side_of_a_coordinate_pole() {
    use openkernel_model::{block, intersect, tessellate, FacetOptions};
    use openkernel_topo::Sense;
    use std::f64::consts::PI;

    let radius = 0.04;
    let stock = sphere(&Frame::world(), radius).unwrap();
    let n = Vec3::new(-2., 1., 1.).normalized().unwrap();
    let low = -0.28 * radius;
    for offset in [-2e-7, 0., 2e-7] {
        let high = n.z * radius + offset;
        let axis = Frame::from_z(n * low, n).unwrap();
        let slab = block(&axis, 0.2, 0.2, high - low).unwrap();
        let mut band = intersect(&stock, &slab).unwrap();
        let expected = PI * ((high - low) * radius * radius - (high.powi(3) - low.powi(3)) / 3.);
        let area =
            PI * (2. * radius * (high - low) + 2. * radius * radius - low * low - high * high);
        let side = band
            .faces()
            .find(|&f| band.face(f).loops.len() == 2)
            .unwrap();
        let original = band.face(side).surface.unwrap();
        let orientation = band.face_orientation(side).unwrap();
        // Simulate an imported part with the original sphere axes.
        let old = openkernel_geom::Sphere::new(Vec3::ZERO, radius, Vec3::Z, Vec3::X).unwrap();
        let sid = band.add_surface(old, Sense::Positive);
        band.set_face_surface(side, Some(sid), orientation);
        band.discard_if_unused(original);
        let xt = openkernel_xt::write_text(&[&band], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
        compare(&band, &copy).unwrap();
        let file = write_text(&copy, Schema::Ap242).unwrap();
        let step = read_text(&file).unwrap().remove(0);
        for body in [&band, &copy, &step] {
            assert_eq!(check(body), []);
            let mass = mass_properties(body).unwrap();
            assert!(
                (mass.volume / expected - 1.).abs() < 1e-10,
                "{offset} {mass:?}"
            );
            assert!((mass.area / area - 1.).abs() < 1e-10);
            let mesh = tessellate(body, &FacetOptions::new(0.00004, 0.16)).unwrap();
            assert!(mesh.is_closed());
            assert!((mesh.volume() / expected - 1.).abs() < 0.005);
        }
        let wall = step
            .faces()
            .find(|&f| step.face(f).loops.len() == 2)
            .unwrap();
        let Surface::Sphere(s) = step
            .surface(step.face(wall).surface.unwrap())
            .def
            .as_basic()
            .unwrap()
        else {
            panic!()
        };
        assert!(n.cross(s.axis).norm() < 1e-12);
        assert_eq!(band.face(side).surface, Some(sid));
    }
}

#[test]
fn tilted_flats_on_opposite_sides_of_a_ball() {
    use openkernel_model::{tessellate, FacetOptions};
    use std::f64::consts::PI;

    let radius = 0.04;
    let stock = sphere(&Frame::world(), radius).unwrap();
    let a = 0.8 * radius;
    let first = split_by_plane(&stock, Vec3::Z * a, Vec3::Z)
        .unwrap()
        .below
        .unwrap();
    // The second rim grazes the original south pole. The two removed
    // caps are disjoint, so we can subtract their integrals separately.
    let n = Vec3::new(0.6, 0., -0.8);
    for offset in [-2e-7, 0., 2e-7] {
        let b = a + offset;
        let part = split_by_plane(&first, n * b, n).unwrap().below.unwrap();
        let cap = |d: f64| PI * (radius - d).powi(2) * (2. * radius + d) / 3.;
        let v = 4. * PI * radius.powi(3) / 3. - cap(a) - cap(b);
        let area = PI * (4. * radius.powi(2) - (radius - a).powi(2) - (radius - b).powi(2));
        let m = |d: f64| PI / 4. * (radius.powi(2) - d.powi(2)).powi(2);
        let centre = -(Vec3::Z * m(a) + n * m(b)) / v;
        let xt = openkernel_xt::write_text(&[&part], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
        compare(&part, &copy).unwrap();
        let file = write_text(&copy, Schema::Ap242).unwrap();
        assert_eq!(file.matches("PCURVE(").count(), 2);
        let step = read_text(&file).unwrap().remove(0);
        for body in [&part, &copy, &step] {
            assert_eq!(check(body), []);
            let mass = mass_properties(body).unwrap();
            assert!((mass.volume / v - 1.).abs() < 1e-9, "{offset} {mass:?}");
            assert!((mass.area / area - 1.).abs() < 1e-9, "{offset} {mass:?}");
            assert!(mass.centre.distance(centre) < 1e-10);
            let mesh = tessellate(body, &FacetOptions::new(0.00004, 0.16)).unwrap();
            assert!(mesh.is_closed());
            assert!((mesh.volume() / v - 1.).abs() < 0.005);
        }
    }
}

/// The balls that the faces of a body are on.
fn balls(body: &openkernel_topo::Body) -> Vec<(openkernel_topo::FaceId, openkernel_geom::Sphere)> {
    (body.faces())
        .filter_map(
            |f| match body.surface(body.face(f).surface?).def.as_basic()? {
                Surface::Sphere(s) => Some((f, *s)),
                _ => None,
            },
        )
        .collect()
}

#[test]
fn a_corner_that_is_an_eighth_of_a_ball_is_written_from_its_pole() {
    use openkernel_model::{blend_edges, block};
    let tilt = Frame::from_z(Vec3::new(0.02, -0.01, 0.03), Vec3::new(2., -1., 3.)).unwrap();
    for frame in [Frame::world(), tilt] {
        let bar = block(&frame, 0.04, 0.03, 0.02).unwrap();
        let body = blend_edges(&bar, &bar.edges().collect::<Vec<_>>(), 0.003).unwrap();
        let before = mass_properties(&body).unwrap();
        for schema in [Schema::Ap203, Schema::Ap214, Schema::Ap242] {
            let file = write_text(&body, schema).unwrap();
            // Its three edges are a latitude and two meridians, which need
            // no traces, and traces would only be near them.
            assert!(!file.contains("PCURVE("));
            let back = read_text(&file).unwrap().remove(0);
            assert_eq!(check(&back), []);
            let balls = balls(&back);
            assert_eq!(balls.len(), 8);
            for (face, ball) in balls {
                let fins = back.loop_(back.face(face).loops[0]).fins();
                let away = |fin| back.position(back.fin_vertex(fin).unwrap()) - ball.centre;
                let mut lines = [0.; 3];
                for (line, &fin) in lines.iter_mut().zip(fins) {
                    *line = away(fin).dot(ball.axis) / ball.radius;
                }
                lines.sort_by(f64::total_cmp);
                assert!((lines[2] - 1.).abs() < 1e-12 && lines[1].abs() < 1e-12);
                assert!(lines[0].abs() < 1e-12);
            }
            let after = mass_properties(&back).unwrap();
            assert!((before.volume / after.volume - 1.).abs() < 1e-12);
            assert!((before.area / after.area - 1.).abs() < 1e-12);
        }
    }
}

#[test]
fn eighths_that_share_a_ball_keep_the_traces_of_their_edges() {
    use openkernel_model::{block, intersect, unite};
    // Opposite eighths of one ball, joined by a cube inside it.
    let part = |low: Vec3, size: f64| block(&Frame::at(low), size, size, size).unwrap();
    let corner = |low: f64| part(Vec3::new(low + 0.5, low + 0.5, low), 1.);
    let mut stock = part(Vec3::new(0., 0., -0.4), 0.8);
    for low in [0., -1.] {
        stock = unite(&stock, &corner(low)).unwrap();
    }
    let body = intersect(&stock, &sphere(&Frame::world(), 0.9).unwrap()).unwrap();
    let held = balls(&body);
    assert_eq!(held.len(), 2);
    assert_eq!(held[0].1, held[1].1);
    let before = mass_properties(&body).unwrap();
    let file = write_text(&body, Schema::Ap214).unwrap();
    assert_eq!(file.matches("PCURVE(").count(), 6);
    let back = read_text(&file).unwrap().remove(0);
    assert_eq!(check(&back), []);
    assert_eq!(balls(&back).len(), 2);
    let after = mass_properties(&back).unwrap();
    assert!((before.volume / after.volume - 1.).abs() < 1e-8);
    assert!((before.area / after.area - 1.).abs() < 1e-8);
}
