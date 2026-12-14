//! Open and closed collars. Cutting flush with either cap tests
//! coplanar cancellation and the annular face that remains.
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cone, cylinder, mass_properties, subtract};
use openkernel_topo::{check, compare, Body};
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
            let mut ends = [t, t];
            let mut opening = 0.;
            for i in 0..2 {
                if (mask >> i) & 1 != 0 {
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
            // Each open end removes a disk from both closed skin areas.
            verify(&wall, v - w, a + b - 2. * opening, centre);
            assert_eq!(wall.census().regions, if mask == 0 { 3 } else { 2 });
        }
    }
}
