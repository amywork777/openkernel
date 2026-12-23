//! Frozen guided-loft gap: five sections with five distinct quadratic
//! denominators and several open rails. Every case has two positive controls:
//! the same rails over one shared denominator, and one rail over all five.
//! The expected surface is a closed form; refusals are recorded, not fatal.
use openkernel_geom::{KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{loft_sheet, mass_properties, SheetGuide, SheetLoftOptions};
use openkernel_topo::Body;
use std::{error::Error, fmt::Write, path::Path};

const STATIONS: [f64; 5] = [0., 0.25, 0.5, 0.75, 1.];
const VARYING: [f64; 5] = [0.6, 0.9, 1.2, 0.8, 0.7];
const SHARED: [f64; 5] = [0.9; 5];
const PATH: [f64; 4] = [1., 0.8, 1.2, 1.];
/// Interior knots of the spline sections: different values and multiplicities.
const BREAKS: [&[f64]; 5] = [&[0.4], &[0.4, 0.4], &[0.65], &[0.4, 0.65], &[]];
/// Independent rail deformations; each vanishes at every section station.
const BUMPS: [Vec3; 3] = [
    Vec3::new(0.3, 0.1, -0.2),
    Vec3::new(-0.2, 0.25, 0.15),
    Vec3::new(0.1, -0.3, 0.2),
];

struct Mode {
    rational: bool,
    splines: bool,
    rails: &'static [f64],
}
const MODES: [Mode; 6] = [
    Mode {
        rational: false,
        splines: false,
        rails: &[0., 1.],
    },
    Mode {
        rational: true,
        splines: false,
        rails: &[0., 1.],
    },
    Mode {
        rational: false,
        splines: false,
        rails: &[0.2, 0.7],
    },
    Mode {
        rational: false,
        splines: false,
        rails: &[0., 0.45, 1.],
    },
    Mode {
        rational: false,
        splines: true,
        rails: &[0., 1.],
    },
    Mode {
        rational: true,
        splines: true,
        rails: &[0.25, 0.8],
    },
];
/// Scale, section reversal, rigid pose. Every pair of settings occurs.
const FRAMES: [(f64, bool, bool); 4] = [
    (0.01, false, true),
    (0.01, true, false),
    (1., false, false),
    (1., true, true),
];

// Scalar polynomials by ascending powers.
fn times(a: &[f64], b: &[f64]) -> Vec<f64> {
    let mut c = vec![0.; a.len() + b.len() - 1];
    for (i, x) in a.iter().enumerate() {
        for (j, y) in b.iter().enumerate() {
            c[i + j] += x * y;
        }
    }
    c
}
fn plus(a: &mut Vec<f64>, b: &[f64], scale: f64) {
    if a.len() < b.len() {
        a.resize(b.len(), 0.);
    }
    for (x, y) in a.iter_mut().zip(b) {
        *x += y * scale;
    }
}
fn at(a: &[f64], t: f64) -> f64 {
    a.iter().rev().fold(0., |s, c| s * t + c)
}
fn bernstein(a: &[f64], degree: usize) -> Vec<f64> {
    let choose = |n: usize, k: usize| (0..k).fold(1., |v, i| v * (n - i) as f64 / (i + 1) as f64);
    (0..=degree)
        .map(|j| {
            let terms = a.iter().enumerate().take(j + 1);
            terms
                .map(|(k, c)| c * choose(j, k) / choose(degree, k))
                .sum()
        })
        .collect()
}
fn lagrange(nodes: &[f64], i: usize) -> Vec<f64> {
    let others = (0..nodes.len()).filter(|&j| j != i);
    others.fold(vec![1.], |p, j| {
        let d = nodes[i] - nodes[j];
        times(&p, &[-nodes[j] / d, 1. / d])
    })
}
fn components(p: Vec3) -> [f64; 3] {
    [p.x, p.y, p.z]
}

/// Translation path q=N/W: a cubic, rational or polynomial.
fn path(rational: bool) -> ([Vec<f64>; 3], Vec<f64>) {
    let powers = [
        [1., -3., 3., -1.],
        [0., 3., -6., 3.],
        [0., 0., 3., -3.],
        [0., 0., 0., 1.],
    ];
    let offsets = [
        Vec3::ZERO,
        Vec3::new(0.4 / 3., -0.3 / 6., 1.),
        Vec3::new(0.4 / 3., 0.3 / 6., 2.),
        Vec3::Z * 3.,
    ];
    let weights = if rational { PATH } else { [1.; 4] };
    let mut n = [vec![], vec![], vec![]];
    let mut w = Vec::new();
    for ((basis, offset), weight) in powers.iter().zip(offsets).zip(weights) {
        for (n, c) in n.iter_mut().zip(components(offset)) {
            plus(n, basis, c * weight);
        }
        plus(&mut w, basis, weight);
    }
    (n, if rational { w } else { vec![1.] })
}
fn bump() -> Vec<f64> {
    STATIONS.iter().fold(vec![40.], |p, s| times(&p, &[-s, 1.]))
}

/// Section i about its own origin, before translation, scale or pose.
fn local(i: usize, splines: bool, middle: f64) -> NurbsCurve {
    let breaks = if splines { BREAKS[i] } else { &[] };
    let mut knots = vec![0.; 3];
    knots.extend_from_slice(breaks);
    knots.extend([1.; 3]);
    let radius = 1. + 0.2 * STATIONS[i];
    let mut points = Vec::new();
    let mut weights = Vec::new();
    for j in 0..3 + breaks.len() {
        let (a, b) = (knots[j + 1], knots[j + 2]);
        // Every denominator is one global quadratic, held here by its blossom.
        weights.push((1. - a) * (1. - b) + middle * ((1. - a) * b + a * (1. - b)) + a * b);
        let g = (a + b) / 2.;
        let turn = std::f64::consts::FRAC_PI_2 * g;
        let wave = 0.05 * (i as f64 - 2.) * (4. * turn).sin();
        let p = if splines {
            Vec3::new(turn.cos(), turn.sin(), wave)
        } else {
            [Vec3::X, Vec3::X + Vec3::Y, Vec3::Y][j]
        };
        points.push(p * radius);
    }
    if breaks == [0.4, 0.4] {
        // Keep the double knot free of a crease: a C1 homogeneous junction.
        let h = |j: usize| points[j] * weights[j];
        points[2] = (h(1) * 0.6 + h(3) * 0.4) / weights[2];
    }
    NurbsCurve::new(2, KnotVector::new(knots).unwrap(), points, Some(weights)).unwrap()
}

struct Case<'a> {
    mode: &'a Mode,
    rails: &'a [f64],
    middle: [f64; 5],
    frame: (f64, bool, bool),
}
impl Case<'_> {
    fn place(&self, p: Vec3) -> Vec3 {
        let p = p * self.frame.0;
        if !self.frame.2 {
            return p;
        }
        // A rotation about an oblique axis.
        Vec3::new(
            (2. * p.x - p.y + 2. * p.z) / 3. + 2.7,
            (2. * p.x + 2. * p.y - p.z) / 3. - 1.3,
            (-p.x + 2. * p.y + 2. * p.z) / 3. + 0.8,
        )
    }
    fn native(&self, u: f64) -> f64 {
        if self.frame.1 {
            1. - u
        } else {
            u
        }
    }
    fn local(&self, i: usize) -> NurbsCurve {
        local(i, self.mode.splines, self.middle[i])
    }
    fn sections(&self) -> Vec<NurbsCurve> {
        let (n, w) = path(self.mode.rational);
        (0..5)
            .map(|i| {
                let c = self.local(i);
                let t = STATIONS[i];
                let q = Vec3::new(at(&n[0], t), at(&n[1], t), at(&n[2], t)) / at(&w, t);
                let points = c.points().iter().map(|p| self.place(*p + q)).collect();
                let weights = c.weights().map(<[f64]>::to_vec);
                let c = NurbsCurve::new(2, c.knots().clone(), points, weights).unwrap();
                if self.frame.1 {
                    c.reversed()
                } else {
                    c
                }
            })
            .collect()
    }
    /// Quartic interpolant of the section points plus q and the rail's bump.
    fn guides(&self) -> Vec<SheetGuide> {
        let (path, w) = path(self.mode.rational);
        let rail = |(k, &u): (usize, &f64)| {
            let mut n = path.clone();
            for (axis, n) in n.iter_mut().enumerate() {
                for i in 0..5 {
                    let p = components(self.local(i).point(u))[axis];
                    plus(n, &times(&lagrange(&STATIONS, i), &w), p);
                }
                plus(n, &bump(), components(BUMPS[k])[axis]);
            }
            let degree = n[0].len() - 1;
            let [x, y, z] = n.map(|n| bernstein(&n, degree));
            let w = bernstein(&w, degree);
            let points = (0..=degree)
                .map(|j| self.place(Vec3::new(x[j], y[j], z[j]) / w[j]))
                .collect();
            let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
            SheetGuide {
                parameter: self.native(u),
                curve: NurbsCurve::new(degree, knots, points, self.mode.rational.then_some(w))
                    .unwrap(),
            }
        };
        self.rails.iter().enumerate().map(rail).collect()
    }
    /// Lagrange blend of the sections, plus q, plus the rail bumps blended by
    /// the transverse Lagrange basis over the rail parameters.
    fn deviation(&self, body: &Body) -> f64 {
        let locals: Vec<_> = (0..5).map(|i| self.local(i)).collect();
        let (n, w) = path(self.mode.rational);
        deviation(body, |u, v| {
            let u = self.native(u);
            let mut p = Vec3::new(at(&n[0], v), at(&n[1], v), at(&n[2], v));
            for (k, d) in BUMPS.iter().enumerate().take(self.rails.len()) {
                p += *d * (at(&bump(), v) * at(&lagrange(self.rails, k), u));
            }
            p = p / at(&w, v);
            for (i, c) in locals.iter().enumerate() {
                p += c.point(u) * at(&lagrange(&STATIONS, i), v);
            }
            self.place(p)
        })
    }
}
fn deviation(body: &Body, want: impl Fn(f64, f64) -> Vec3) -> f64 {
    let face = body.faces().next().unwrap();
    let support = body.surface(body.face(face).surface.unwrap());
    let Surface::Nurbs(s) = support.def.as_basic().unwrap() else {
        panic!("spline support")
    };
    let mut worst = 0_f64;
    for i in 0..=48 {
        for j in 0..=24 {
            let (u, v) = (i as f64 / 48., j as f64 / 24.);
            worst = worst.max(s.point(u, v).distance(want(u, v)));
        }
    }
    worst
}
fn topology(body: &Body) -> Result<(), Box<dyn Error>> {
    let counts = (
        body.faces().count(),
        body.edges().count(),
        body.vertices().count(),
    );
    if !openkernel_topo::check(body).is_empty() || counts != (1, 4, 4) {
        return Err(format!("unexpected topology {counts:?}").into());
    }
    Ok(())
}
fn export(body: &Body, out: &Path, stem: &str) -> Result<(), Box<dyn Error>> {
    topology(body)?;
    let area = mass_properties(body)?.area;
    let same = |bodies: Vec<Body>| -> Result<(), Box<dyn Error>> {
        let [read] = &bodies[..] else {
            return Err("readback body count".into());
        };
        topology(read)?;
        if (mass_properties(read)?.area / area - 1.).abs() >= 1e-7 {
            return Err("readback area".into());
        }
        Ok(())
    };
    for (label, schema) in [
        ("Ap214", openkernel_step::Schema::Ap214),
        ("Ap242", openkernel_step::Schema::Ap242),
    ] {
        let step = openkernel_step::write_text(body, schema)?;
        std::fs::write(out.join(format!("{stem}-{label}.step")), &step)?;
        same(openkernel_step::read_text(&step)?)?;
    }
    let xt = openkernel_xt::write_text(&[body], &Default::default())?;
    std::fs::write(out.join(format!("{stem}.x_t")), &xt)?;
    same(openkernel_xt::read_text(&xt)?)
}
/// One JSON object: the loft's outcome, whatever it is.
fn record(
    out: &Path,
    stem: &str,
    head: &str,
    sections: &[NurbsCurve],
    options: &SheetLoftOptions,
    measure: impl Fn(&Body) -> f64,
) -> String {
    let mut row = format!("{{\"stem\":{stem:?},{head}");
    match loft_sheet(sections, options) {
        Ok(body) => {
            let face = body.faces().next().unwrap();
            let support = body.surface(body.face(face).surface.unwrap());
            let Surface::Nurbs(s) = support.def.as_basic().unwrap() else {
                panic!("spline support")
            };
            let exchange = export(&body, out, stem).err().map(|e| e.to_string());
            write!(
                row,
                ",\"accepted\":true,\"degrees\":[{},{}],\"controls\":[{},{}],\"native_area\":{},\"native_position_error\":{},\"exchange_error\":{}",
                s.u_degree(),
                s.v_degree(),
                s.counts().0,
                s.counts().1,
                mass_properties(&body).unwrap().area,
                measure(&body),
                exchange.map_or("null".into(), |e| format!("{e:?}")),
            )
            .unwrap();
        }
        Err(e) => write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string()).unwrap(),
    }
    // A rail moved off its stations is a true negative on every build.
    let mut moved = options.clone();
    let last = moved.guides.last_mut().unwrap();
    let step = 1e-4 * sections[0].points()[0].distance(sections[0].points()[2]);
    last.curve = last
        .curve
        .transformed(&Transform::translation(Vec3::X * step));
    let moved = loft_sheet(sections, &moved).err().map(|e| e.to_string());
    write!(
        row,
        ",\"moved_rail_error\":{}}}",
        moved.map_or("null".into(), |e| format!("{e:?}"))
    )
    .unwrap();
    row
}
/// The original growth diagnostic: quadratic skins of arcs over straight
/// rails. Sizes other than five sections with two rails are measurements.
fn growth(out: &Path, count: usize, rails: usize, shared: bool) -> String {
    let middle = [0.6, 0.9, 1.2, 0.8, 0.7, 1., 0.65, 1.1, 0.75];
    let bezier = |points: Vec<Vec3>, weights| {
        let degree = points.len() - 1;
        let knots = KnotVector::bezier(degree, 0., 1.).unwrap();
        NurbsCurve::new(degree, knots, points, weights).unwrap()
    };
    let stations: Vec<_> = (0..count).map(|i| i as f64 / (count - 1) as f64).collect();
    let sections: Vec<_> = (0..count)
        .map(|i| {
            let z = Vec3::Z * (3. * stations[i]);
            let points = vec![Vec3::X + z, Vec3::X + Vec3::Y + z, Vec3::Y + z];
            let w = if shared { 0.9 } else { middle[i] };
            bezier(points, Some(vec![1., w, 1.]))
        })
        .collect();
    let guides = [(0., Vec3::X), (1., Vec3::Y)][..rails]
        .iter()
        .map(|&(parameter, p)| SheetGuide {
            parameter,
            curve: bezier(vec![p, p + Vec3::Z * 3.], None),
        })
        .collect();
    let options = SheetLoftOptions {
        degree: 2,
        parameters: Some(stations.clone()),
        guides,
    };
    let kind = match (count, rails, shared) {
        (5, 2, false) => "target",
        (5, 1, false) => "one-guide",
        (5, 2, true) => "same-weight",
        _ => "probe",
    };
    let head = format!("\"kind\":{kind:?},\"growth\":true,\"count\":{count},\"rails\":{rails}");
    record(
        out,
        &format!("growth-{count}-{rails}-{kind}"),
        &head,
        &sections,
        &options,
        |body| {
            // Stations and rails only; the referee holds the full reference.
            let face = body.faces().next().unwrap();
            let support = body.surface(body.face(face).surface.unwrap());
            let Surface::Nurbs(s) = support.def.as_basic().unwrap() else {
                panic!("spline support")
            };
            let mut worst = 0_f64;
            for i in 0..=256 {
                let t = i as f64 / 256.;
                for (c, &v) in sections.iter().zip(&stations) {
                    worst = worst.max(s.point(t, v).distance(c.point(t)));
                }
                for (u, p) in [(0., Vec3::X), (1., Vec3::Y)] {
                    worst = worst.max(s.point(u, t).distance(p + Vec3::Z * (3. * t)));
                }
            }
            worst
        },
    )
}
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let mut rows = Vec::new();
    for (m, mode) in MODES.iter().enumerate() {
        for frame in FRAMES {
            let (scale, reverse, pose) = frame;
            for (kind, rails, middle) in [
                ("target", mode.rails, VARYING),
                ("same-weight", mode.rails, SHARED),
                ("one-guide", &mode.rails[..1], VARYING),
            ] {
                let case = Case {
                    mode,
                    rails,
                    middle,
                    frame,
                };
                let options = SheetLoftOptions {
                    degree: 4,
                    parameters: Some(STATIONS.to_vec()),
                    guides: case.guides(),
                };
                let head = format!(
                    "\"kind\":{kind:?},\"growth\":false,\"mode\":{m},\"scale\":{scale},\"reverse\":{reverse},\"pose\":{pose}"
                );
                rows.push(record(
                    &out,
                    &format!("{m}-{scale}-{reverse}-{pose}-{kind}"),
                    &head,
                    &case.sections(),
                    &options,
                    |body| case.deviation(body),
                ));
            }
        }
    }
    for (count, rails, shared) in [
        (5, 2, false),
        (5, 2, true),
        (5, 1, false),
        (6, 1, false),
        (6, 2, false),
        (7, 1, false),
        (7, 2, false),
        (8, 1, false),
        (8, 2, false),
        (9, 1, false),
        (9, 2, false),
    ] {
        rows.push(growth(&out, count, rails, shared));
    }
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
    println!("Recorded {} guided loft outcomes", rows.len());
}
