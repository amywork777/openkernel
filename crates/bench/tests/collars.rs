//! Analytic offsets and hollow solids. Cutting flush with either cap tests
//! coplanar cancellation and the annular face that remains.
use openkernel_corpus::rounded::{parallel_box, parallel_wall};
use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::{
    block, cone, cylinder, hollow, mass_properties, offset_body, sphere, subtract, torus,
};
use openkernel_topo::{check, compare, Body, FaceId};
use std::f64::consts::PI;

fn verify(result: &Body, volume: f64, area: f64, centre: Vec3) {
    let faults = check(result);
    assert!(faults.is_empty(), "{faults:?}");
    let xt = openkernel_xt::write_text(&[result], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
    compare(result, &copy).unwrap();
    let file = openkernel_step::write_text(&copy, openkernel_step::Schema::Ap214).unwrap();
    let step = openkernel_step::read_text(&file).unwrap();
    assert_eq!(step.len(), 1);
    for b in [result, &copy, &step[0]] {
        let m = mass_properties(b).unwrap();
        assert!((m.volume - volume).abs() < 1e-7, "{m:?}, volume {volume}");
        assert!((m.area - area).abs() < 1e-7, "{m:?}, area {area}");
        assert!(m.centre.distance(centre) < 1e-7, "{m:?}, centre {centre:?}");
    }
}

fn frame() -> Frame {
    Frame::from_z(Vec3::new(-3., 6., 5.), Vec3::new(2., 3., 6.)).unwrap()
}

// Volume, first moment about the base plane and total area of a
// truncated cone. Equal radii give a cylindrical collar.
fn integral(a: f64, b: f64, h: f64) -> (f64, f64, f64) {
    let volume = PI * h * (a * a + a * b + b * b) / 3.;
    let moment = PI * h * h * (a * a + 2. * a * b + 3. * b * b) / 12.;
    let area = PI * (a * a + b * b + (a + b) * (a - b).hypot(h));
    (volume, moment, area)
}

#[test]
fn top_bottom_both_and_neither_cap_open() {
    let f = frame();
    let t = 0.5;
    for (lo, hi) in [(5., 2.), (2., 5.), (3., 3.)] {
        let outer = if lo == hi {
            cylinder(&f, lo, 4.)
        } else {
            cone(&f, lo, hi, 4.)
        }
        .unwrap();
        let k = (hi - lo) / 4.;
        let shift = t * 1_f64.hypot(k);
        let (v, m, a) = integral(lo, hi, 4.);
        for mask in 0..4 {
            let mut open = Vec::new();
            let mut ends = [t, t];
            let mut opening = 0.;
            for i in 0..2 {
                if (mask >> i) & 1 != 0 {
                    open.push(cap(&outer, &f, 4. * i as f64));
                    ends[i] = 0.;
                    opening += PI * ([lo, hi][i] - shift).powi(2);
                }
            }
            let [bottom, top] = ends;
            let (w, n, b) = integral(
                lo - shift + bottom * k,
                hi - shift - top * k,
                4. - bottom - top,
            );
            let centre = f.point(0., 0., (m - n - bottom * w) / (v - w));
            let placement = Frame::from_z(f.point(0., 0., bottom), f.z()).unwrap();
            let h = 4. - bottom - top;
            let inner = if lo == hi {
                cylinder(&placement, lo - shift, h)
            } else {
                cone(&placement, lo - shift + bottom * k, hi - shift - top * k, h)
            }
            .unwrap();
            let wall = subtract(&outer, &inner)
                .unwrap_or_else(|e| panic!("lo={lo} hi={hi} mask={mask}: {e:?}"));
            let direct = hollow(&outer, t, &open)
                .unwrap_or_else(|e| panic!("direct lo={lo} hi={hi} mask={mask}: {e:?}"));
            for wall in [wall, direct] {
                // Each open end removes a disk from both closed skin areas.
                verify(&wall, v - w, a + b - 2. * opening, centre);
                assert_eq!(wall.census().regions, if mask == 0 { 3 } else { 2 });
            }
        }
    }
}

fn cap(body: &Body, f: &Frame, z: f64) -> FaceId {
    body.faces()
        .find(|&face| {
            let s = body
                .surface(body.face(face).surface.unwrap())
                .def
                .as_basic()
                .unwrap();
            matches!(s, Surface::Plane(p) if p.normal.cross(f.z()).norm() < 1e-10
                && (p.point - f.point(0., 0., z)).dot(f.z()).abs() < 1e-10)
        })
        .unwrap()
}

#[test]
fn inward_and_outward_parallel_faces_in_a_tilted_frame() {
    let f = frame();
    let centre = f.point(0., 0., 2.);
    for d in [-0.5, 0.375] {
        let (x, y, h) = (6. + 2. * d, 8. + 2. * d, 4. + 2. * d);
        let result = offset_body(&block(&f, 6., 8., 4.).unwrap(), d).unwrap();
        verify(&result, x * y * h, 2. * (x * y + x * h + y * h), centre);
        let r = 3. + d;
        let result = offset_body(&cylinder(&f, 3., 4.).unwrap(), d).unwrap();
        verify(&result, PI * r * r * h, 2. * PI * r * (r + h), centre);
        let result = offset_body(&sphere(&f, 3.).unwrap(), d).unwrap();
        verify(
            &result,
            4. * PI * r * r * r / 3.,
            4. * PI * r * r,
            f.origin(),
        );
        let t = 1. + d;
        let result = offset_body(&torus(&f, 3., 1.).unwrap(), d).unwrap();
        verify(&result, 6. * PI * PI * t * t, 12. * PI * PI * t, f.origin());
    }
}

#[test]
fn moving_caps_and_both_cone_tapers() {
    let f = frame();
    for (lo, hi) in [(5., 2.), (2., 5.)] {
        let b = cone(&f, lo, hi, 4.).unwrap();
        let slope = (hi - lo) / 4.;
        for d in [-0.5, 0.25] {
            // At fixed height the radial shift is 5d/4. Each cap also
            // shifts along the axis, in opposite directions.
            let a = lo + (1.25 - slope) * d;
            let b1 = hi + (1.25 + slope) * d;
            let h = 4. + 2. * d;
            let sum = a * a + a * b1 + b1 * b1;
            let z = -d + h * (a * a + 2. * a * b1 + 3. * b1 * b1) / (4. * sum);
            let v = PI * h * sum / 3.;
            let area = PI * (a * a + b1 * b1 + (a + b1) * 1.25 * h);
            let result = offset_body(&b, d).unwrap();
            verify(&result, v, area, f.point(0., 0., z));
        }
    }
}

#[test]
fn tangent_patches_and_nested_skins_move_with_their_normals() {
    let solid = parallel_box(1.).body;
    let thin = parallel_wall(1., 0.5).body;
    for d in [-0.125, 0.25] {
        let expected = parallel_box(1. + d);
        let b = offset_body(&solid, d).unwrap();
        assert_eq!(b.census().faces, 26);
        verify(&b, expected.volume, expected.area, Vec3::Z * 5.);
        let expected = parallel_wall(1. + d, 0.5 - d);
        let b = offset_body(&thin, d).unwrap();
        assert_eq!(b.census().faces, 52);
        verify(&b, expected.volume, expected.area, Vec3::Z * 5.);
    }
}

#[test]
fn open_top_after_rolling_the_lower_rim() {
    let f = Frame::world();
    let blank = cylinder(&f, 4., 5.).unwrap();
    let lower = blank
        .edges()
        .find(|&e| blank.edge_curve(e).unwrap().0.point(0.).z.abs() < 1e-10)
        .unwrap();
    let rounded = openkernel_model::blend_edges(&blank, &[lower], 1.5).unwrap();
    let expected = openkernel_corpus::turned::rounded_cup();
    let centre = mass_properties(&expected.body).unwrap().centre;
    let cup = hollow(&rounded, 1., &[cap(&rounded, &f, 5.)]).unwrap();
    verify(&cup, expected.volume, expected.area, centre);
}

#[test]
fn independent_cap_shifts_on_a_tilted_box() {
    let f = frame();
    let input = block(&f, 6., 8., 4.).unwrap();
    let top = cap(&input, &f, 4.);
    let bottom = cap(&input, &f, 0.);
    let moved =
        openkernel_model::offset_faces(&input, 0., &[(top, 1.25), (bottom, -0.25)].into()).unwrap();
    verify(
        &moved,
        6. * 8. * 5.,
        2. * (6. * 8. + 6. * 5. + 8. * 5.),
        f.point(0., 0., 2.75),
    );
}
