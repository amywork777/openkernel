//! Fitted offsets and rolling-ball surfaces on a three-lobed prism.
use openkernel_bench::Samples;
use openkernel_geom::{Curve, KnotVector, NurbsCurve};
use openkernel_math::Vec3;
use openkernel_model::{blend_edges, loft, mass_properties, offset_body};
use openkernel_step as step;
use openkernel_topo::{check, compare, Body};
use openkernel_xt as xt;
use std::{f64::consts::PI, hint::black_box};

const H: f64 = 4.;

fn section(z: f64) -> Curve {
    let poles = (0..15)
        .map(|i| {
            let t = PI * ((i + 11) % 12) as f64 / 6.;
            let r = 2. + 0.25 * (3. * t).cos();
            Vec3::new(r * t.cos(), r * t.sin(), z)
        })
        .collect();
    let knots = KnotVector::new((0..19).map(|i| i as f64 - 3.).collect()).unwrap();
    Curve::Nurbs(NurbsCurve::new(3, knots, poles, None).unwrap())
}

// Extrapolate inscribed polygon area and perimeter independently of
// surface quadrature. Each cubic span has the same number of chords.
fn measure(section: &Curve) -> (f64, f64) {
    let polygon = |n| {
        let mut p = section.point(0.);
        let (mut a, mut l) = (0., 0.);
        for i in 1..=n {
            let q = section.point(12. * i as f64 / n as f64);
            a += p.cross(q).z * 0.5;
            l += p.distance(q);
            p = q;
        }
        (a, l)
    };
    let (a, l) = polygon(12 * 256);
    let (b, m) = polygon(12 * 512);
    ((4. * b - a) / 3., (4. * m - l) / 3.)
}

fn run(
    label: &str,
    input: &Body,
    solve: impl Fn(&Body) -> Body,
    faces: usize,
    volume: f64,
    area: f64,
) {
    let mut fit = Samples::default();
    let mut xt_io = Samples::default();
    let mut step_io = Samples::default();
    let mut mass = Samples::default();
    for i in 0..8 {
        let build = || solve(black_box(input));
        let body = if i == 0 { build() } else { fit.time(build) };
        let xt = || {
            let text = xt::write_text(&[&body], &Default::default()).unwrap();
            let parts = xt::read_text(&text).unwrap();
            (text, parts)
        };
        let step = || {
            let text = step::write_text(&body, step::Schema::Ap214).unwrap();
            let parts = step::read_text(&text).unwrap();
            (text, parts)
        };
        let (x, xb) = if i == 0 { xt() } else { xt_io.time(xt) };
        let (s, sb) = if i == 0 { step() } else { step_io.time(step) };
        assert_eq!((xb.len(), sb.len()), (1, 1));
        compare(&body, &xb[0]).unwrap();
        // Measure each decoded body independently, outside the I/O timers.
        for b in [&xb[0], &sb[0]] {
            assert_eq!(check(b), []);
            let c = b.census();
            assert_eq!((c.faces, c.edges, c.vertices), (faces, faces - 1, 0));
            let calc = || mass_properties(black_box(b)).unwrap();
            let m = if i == 0 { calc() } else { mass.time(calc) };
            assert!(
                (m.volume / volume - 1.).abs() < 1e-7,
                "{label} volume {} vs {volume}",
                m.volume
            );
            assert!(
                (m.area / area - 1.).abs() < 1e-7,
                "{label} area {} vs {area}",
                m.area
            );
            assert!(m.centre.distance(Vec3::Z * (H / 2.)) < 1e-7);
        }
        if i == 0 {
            println!(
                "{label}, {faces} faces, XT {} bytes, STEP {} bytes",
                x.len(),
                s.len()
            );
        }
    }
    fit.report("solve", 1., "bodies");
    xt_io.report("XT save and load", 1., "bodies");
    step_io.report("STEP save and load", 1., "bodies");
    mass.report("decoded mass", 1., "bodies");
}

fn main() {
    let end = section(0.);
    let (a, p) = measure(&end);
    let prism = loft(&[end, section(H)], &Default::default()).unwrap();

    // A parallel curve displaced by s has length p + 2πs, so it
    // encloses area a + ps + πs² until its first singularity.
    let d = 0.1;
    let cap = a + p * d + PI * d * d;
    let h = H + 2. * d;
    run(
        "offset",
        &prism,
        |b| offset_body(b, d).unwrap(),
        3,
        cap * h,
        2. * cap + (p + 2. * PI * d) * h,
    );

    // At height z above the start of a round, inset by
    // s = r - sqrt(r²-z²). Integrate lost area and band length.
    let r = 0.2;
    let lost = p * r * r * (1. - PI / 4.) - PI * r * r * r * (5. / 3. - PI / 2.);
    let band = r * (p * PI / 2. - 2. * PI * r * (PI / 2. - 1.));
    let caps = 2. * (a - p * r + PI * r * r);
    let rims: Vec<_> = prism.edges().collect();
    run(
        "both rims",
        &prism,
        |b| blend_edges(b, &rims, r).unwrap(),
        5,
        a * H - 2. * lost,
        caps + p * (H - 2. * r) + 2. * band,
    );
}
