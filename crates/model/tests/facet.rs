//! Tessellation gives a watertight, outward-facing mesh within tolerance of the body.

use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    blend_edges, block, cone, cylinder, mass_properties, revolve, sphere, tessellate, torus,
    FacetError, FacetOptions, Mesh, Profile,
};
use openkernel_topo::Body;
use std::f64::consts::PI;

fn tilted() -> Frame {
    Frame::from_z(Vec3::new(3.0, -2.0, 1.0), Vec3::new(1.0, 2.0, 2.0)).unwrap()
}

/// The greatest distance from the middle of a facet, or of one of its
/// sides, to the surface of its face.
fn worst_gap(body: &Body, mesh: &Mesh) -> f64 {
    let mut worst: f64 = 0.0;
    for (triangle, &face) in mesh.triangles.iter().zip(&mesh.faces) {
        let surface = body
            .surface(body.face(face).surface.unwrap())
            .def
            .as_basic()
            .unwrap();
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        for p in [
            (a + b + c) / 3.0,
            (a + b) * 0.5,
            (b + c) * 0.5,
            (c + a) * 0.5,
        ] {
            worst = worst.max(surface.distance_to(p));
        }
    }
    worst
}

/// The greatest angle between the face normals at the two ends of a side
/// of a facet.
fn worst_turn(mesh: &Mesh) -> f64 {
    let mut worst: f64 = 0.0;
    for normals in &mesh.normals {
        for i in 0..3 {
            let (a, b) = (normals[i], normals[(i + 1) % 3]);
            worst = worst.max(a.cross(b).norm().atan2(a.dot(b)));
        }
    }
    worst
}

/// Checks the mesh of a solid: closed, facing outward, close to the faces
/// in distance and in direction, and enclosing the expected volume.
fn assert_good(name: &str, body: &Body, options: &FacetOptions, volume: f64, area: f64) -> Mesh {
    let mesh = tessellate(body, options).unwrap_or_else(|e| panic!("{name}: {e}"));
    assert!(mesh.is_closed(), "{name}: the mesh is not watertight");
    assert_eq!(mesh.triangles.len(), mesh.normals.len());
    for (triangle, normals) in mesh.triangles.iter().zip(&mesh.normals) {
        let [a, b, c] = triangle.map(|i| mesh.points[i as usize]);
        let flat = (b - a).cross(c - a);
        assert!(flat.norm() > 0.0, "{name}: a facet has no area");
        let flat = flat.normalized().unwrap();
        for normal in normals {
            assert!(normal.is_unit(1e-9));
            assert!(
                normal.dot(flat) > 0.5,
                "{name}: a facet faces away from its face normal"
            );
        }
    }
    let gap = worst_gap(body, &mesh);
    assert!(
        gap <= options.chord * 1.05,
        "{name}: a facet is {gap} from its surface, over {}",
        options.chord
    );
    let turn = worst_turn(&mesh);
    assert!(
        turn <= options.angle * (1.0 + 1e-9),
        "{name}: the normal turns by {turn} along a side, over {}",
        options.angle
    );
    // Inscribed facets lose volume and area in proportion to the chord error.
    let lost = (volume - mesh.volume()) / volume;
    assert!(
        (-1e-12..0.05).contains(&lost),
        "{name}: volume {} against {volume}",
        mesh.volume()
    );
    let lost = (area - mesh.area()) / area;
    assert!(
        (-1e-12..0.05).contains(&lost),
        "{name}: area {} against {area}",
        mesh.area()
    );
    mesh
}

#[test]
fn a_block_is_twelve_exact_triangles() {
    let body = block(&tilted(), 2.0, 3.0, 4.0).unwrap();
    let mesh = assert_good("block", &body, &FacetOptions::default(), 24.0, 52.0);
    assert_eq!((mesh.points.len(), mesh.triangles.len()), (8, 12));
    assert!((mesh.volume() - 24.0).abs() < 1e-12);
    assert!((mesh.area() - 52.0).abs() < 1e-12);
}

#[test]
fn curved_primitives_mesh_watertight_within_tolerance() {
    let frame = tilted();
    let options = FacetOptions::new(0.01, 0.3);
    assert_good(
        "cylinder",
        &cylinder(&frame, 1.5, 4.0).unwrap(),
        &options,
        PI * 2.25 * 4.0,
        2.0 * PI * 1.5 * (1.5 + 4.0),
    );
    assert_good(
        "sphere",
        &sphere(&frame, 2.5).unwrap(),
        &options,
        4.0 / 3.0 * PI * 2.5_f64.powi(3),
        4.0 * PI * 6.25,
    );
    assert_good(
        "torus",
        &torus(&frame, 3.0, 1.0).unwrap(),
        &options,
        2.0 * PI * PI * 3.0,
        4.0 * PI * PI * 3.0,
    );
    let slant = (9.0_f64 + 1.0).sqrt();
    assert_good(
        "frustum",
        &cone(&frame, 2.0, 1.0, 3.0).unwrap(),
        &options,
        PI * 3.0 * 7.0 / 3.0,
        PI * (4.0 + 1.0 + 3.0 * slant),
    );
    let slant = (9.0_f64 + 4.0).sqrt();
    for (base, top) in [(2.0, 0.0), (0.0, 2.0)] {
        assert_good(
            "cone",
            &cone(&frame, base, top, 3.0).unwrap(),
            &options,
            PI * 4.0,
            PI * (4.0 + 2.0 * slant),
        );
    }
}

#[test]
fn blends_and_sweeps_mesh_within_tolerance() {
    // Faces of several kinds meeting along curved edges, at a tolerance
    // where the angle decides the facets and at one where the chord does.
    let brick = block(&Frame::world(), 6.0, 8.0, 10.0).unwrap();
    let edges: Vec<_> = brick.edges().collect();
    let rounded = blend_edges(&brick, &edges, 1.0).unwrap();
    let p = |x: f64, z: f64| Vec3::new(x, 0.0, z);
    let section = [p(0.0, 0.0), p(3.0, 0.0), p(2.0, 2.0), p(0.0, 2.0)];
    let frustum = revolve(
        &Profile::polygon(-Vec3::Y, &section).unwrap(),
        Vec3::ZERO,
        Vec3::Z,
    )
    .unwrap();
    let rims: Vec<_> = frustum.edges().collect();
    let pebble = blend_edges(&frustum, &rims, 0.5).unwrap();
    for (name, body) in [("rounded brick", &rounded), ("pebble", &pebble)] {
        let mass = mass_properties(body).unwrap();
        for options in [FacetOptions::new(0.005, 0.15), FacetOptions::new(1e-4, 0.5)] {
            assert_good(name, body, &options, mass.volume, mass.area);
        }
    }
}

#[test]
fn finer_tolerances_converge_on_the_true_volume() {
    let body = sphere(&Frame::world(), 1.0).unwrap();
    let exact = 4.0 / 3.0 * PI;
    let mut last = f64::INFINITY;
    for chord in [0.1, 0.01, 0.001] {
        let mesh = tessellate(&body, &FacetOptions::new(chord, 1.0)).unwrap();
        assert!(mesh.is_closed());
        let error = (exact - mesh.volume()).abs();
        assert!(error < last, "chord {chord}: error {error} did not shrink");
        assert!(error < 12.0 * chord, "chord {chord}: error {error}");
        last = error;
    }
}

#[test]
fn bad_options_are_refused() {
    let body = sphere(&Frame::world(), 1.0).unwrap();
    assert_eq!(
        tessellate(&body, &FacetOptions::new(0.0, 0.3)),
        Err(FacetError::BadOptions)
    );
    assert_eq!(
        tessellate(&body, &FacetOptions::new(0.01, f64::NAN)),
        Err(FacetError::BadOptions)
    );
}

#[test]
fn spherical_lens_respects_chord_inside_each_triangle() {
    // STEP aligns the poles with the rim axis. In the native fixture
    // both poles lie outside the trimmed region.
    for axis in [Vec3::X, Vec3::Z] {
        check_lens(axis);
    }
}

fn check_lens(axis: Vec3) {
    let ball = |p| sphere(&Frame::from_z(p, axis).unwrap(), 1.).unwrap();
    let a = ball(Vec3::ZERO);
    let b = ball(Vec3::X);
    let lens = openkernel_model::intersect(&a, &b).unwrap();
    for options in [
        FacetOptions::new(0.0005, 0.2),
        FacetOptions::new(0.01, 0.09),
    ] {
        let mesh = assert_good("lens", &lens, &options, 5. * PI / 12., 2. * PI);
        let mut gap = worst_gap(&lens, &mesh);
        for (t, &face) in mesh.triangles.iter().zip(&mesh.faces) {
            let surface = lens
                .surface(lens.face(face).surface.unwrap())
                .def
                .as_basic()
                .unwrap();
            let openkernel_geom::Surface::Sphere(s) = surface else {
                panic!()
            };
            let [a, b, c] = t.map(|i| mesh.points[i as usize] - s.centre);
            // Orthogonal projection of the centre onto the facet. If
            // outside, a side midpoint is closest on an inscribed triangle.
            let n = (b - a).cross(c - a).normalized().unwrap();
            let height = a.dot(n);
            let p = n * height;
            if [(a, b), (b, c), (c, a)]
                .iter()
                .all(|&(x, y)| (y - x).cross(p - x).dot(n) >= 0.)
            {
                gap = gap.max(s.radius - height.abs());
            }
        }
        eprintln!(
            "{} triangles, max gap {gap}, turn {}",
            mesh.triangles.len(),
            worst_turn(&mesh)
        );
        assert!(gap <= options.chord + 1e-12);
        assert!(mesh.triangles.len() < 9000);
    }
}

#[test]
fn keyway_corners_clear_the_faceted_rim() {
    use openkernel_model::subtract;
    let sleeve = cylinder(&Frame::world(), 0.04, 0.01).unwrap();
    let through = Frame::at(-Vec3::Z * 0.01);
    let hole = cylinder(&through, 0.015, 0.03).unwrap();
    let sleeve = subtract(&sleeve, &hole).unwrap();
    let y = 0.005;
    // A 0.2 micron ligament with a ten micron chord tolerance.
    let x = (0.04_f64.powi(2) - y * y).sqrt() - 2e-7;
    let slot = block(&Frame::at(Vec3::new(x / 2., 0., -0.01)), x, 2. * y, 0.03).unwrap();
    let body = subtract(&sleeve, &slot).unwrap();
    let mesh = tessellate(&body, &FacetOptions::new(1e-5, 0.16)).unwrap();
    assert!(mesh.is_closed());
    for z in [0., 0.01] {
        for v in [-y, y] {
            let rim = Vec3::new(x, v, 0.).normalized().unwrap() * 0.04 + Vec3::Z * z;
            assert!(mesh.points.iter().any(|p| p.distance(rim) < 1e-10));
        }
    }
}

#[test]
fn eccentric_bores_clear_round_and_oblique_rims() {
    use openkernel_model::subtract;
    // The 80-sided bore has a sample at -X. The 141-sided blank
    // spans that direction with a chord deeper than the ligament.
    let blank = cylinder(&Frame::world(), 0.04, 0.10).unwrap();
    let bore = cylinder(
        &Frame::at(Vec3::new(-0.0273 + 2e-7, 0., -0.01)),
        0.0127,
        0.12,
    )
    .unwrap();
    let sleeve = subtract(&blank, &bore).unwrap();
    let plane = Frame::from_z(Vec3::Z * 0.05, Vec3::new(0.6, 0., 1.)).unwrap();
    let cut = subtract(&sleeve, &block(&plane, 0.25, 0.25, 0.12).unwrap()).unwrap();
    for b in [&sleeve, &cut] {
        let mesh = tessellate(b, &FacetOptions::new(1e-5, 0.16)).unwrap();
        assert!(mesh.is_closed());
        let volume = mass_properties(b).unwrap().volume;
        assert!((mesh.volume() / volume - 1.).abs() < 0.001);
        assert!(mesh.triangles.len() < 2000);
    }
}

#[test]
fn thin_cylinder_between_oblique_planes() {
    use openkernel_model::subtract;
    let r = 0.04;
    let cylinder = cylinder(&Frame::world(), r, 0.14).unwrap();
    for (a, b) in [(0.57, 0.9), (0.62, 0.78), (0.4, 0.7), (0.6, 0.8)] {
        let gap = 2e-7;
        let delta = (b - a) * r + gap;
        let trim = |z: f64, k: f64, s: f64| {
            let frame = Frame::from_z(Vec3::Z * z, Vec3::new(-k, 0., 1.) * s).unwrap();
            block(&frame, 0.4, 0.4, 0.4).unwrap()
        };
        let lower = subtract(&cylinder, &trim(0.05, a, -1.)).unwrap();
        let ring = subtract(&lower, &trim(0.05 + delta, b, 1.)).unwrap();
        assert!(openkernel_topo::check(&ring).is_empty());
        let expected = PI * r * r * delta;
        assert!((mass_properties(&ring).unwrap().volume / expected - 1.).abs() < 1e-9);
        for chord in [1e-5, 1.3e-5, 2.5e-5, 3.2e-5] {
            let mesh = tessellate(&ring, &FacetOptions::new(chord, 0.2))
                .unwrap_or_else(|e| panic!("{a} {b} {chord} {e:?}"));
            assert!(mesh.is_closed());
            assert!((mesh.volume() / expected - 1.).abs() < 0.005);
        }
    }
}

#[test]
fn hood_with_a_thin_lip_at_the_bridge() {
    // oblique, stress seed 777, index 22. The first chord of the
    // flat rim crosses a spoke of the CDT enclosing triangle.
    let w = 56.57832198389366 * 0.001;
    let r = 19.80241269436278 * 0.001;
    let h = 11.865595355117389 * 0.001;
    let q = 0.5991941734090293;
    let side = cone(&Frame::world(), r, r + 0.04 * w, w).unwrap();
    let plane = Frame::from_z(Vec3::Z * h, Vec3::new(-q, 0., 1.)).unwrap();
    let end = block(&plane, 4. * w, 4. * w, 4. * w).unwrap();
    let hood = openkernel_model::subtract(&side, &end).unwrap();
    let mesh = tessellate(&hood, &FacetOptions::new(h * 0.001, 0.16)).unwrap();
    assert!(mesh.is_closed());
    assert!((mesh.volume() / mass_properties(&hood).unwrap().volume - 1.).abs() < 0.005);
}
