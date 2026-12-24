//! Frozen gap: an open profile swept as a sheet once round a closed smooth path.
//! Controls: the same ring as open parts, halves of a curvature-continuous path
//! or the lines and arcs of a rounded one, and circular rings by exact
//! revolution. Refusals are recorded, not fatal. Native surface samples are
//! written out so that only the independent referee judges position.
use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{
    mass_properties, revolved_sheet, sew_sheets, sweep_sheet, ModelError, SheetSweepOptions,
};
use openkernel_topo::Body;
use std::{
    f64::consts::{FRAC_1_SQRT_2, PI, TAU},
    fmt::Write,
    path::Path,
    sync::Mutex,
};

/// Requested fit, relative to the size of the case.
const TOLERANCE: f64 = 1e-9;
/// Scale, path direction, rigid pose. Every pair of settings occurs.
const FRAMES: [(f64, bool, bool); 4] = [
    (0.01, false, true),
    (0.01, true, false),
    (1., false, false),
    (1., true, true),
];
const HEIGHTS: [f64; 10] = [0., 0.5, 1., 0.3, -0.4, -0.2, 0.6, 0.9, 0., -0.5];
/// Laws that return with their value and slope.
const TWIST: [f64; 4] = [0., 0.3, -0.3, 0.];
const SCALE: [f64; 4] = [1., 1.15, 0.85, 1.];

fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let d = points.len() - 1;
    NurbsCurve::new(d, KnotVector::bezier(d, 0., 1.).unwrap(), points, weights).unwrap()
}
fn profile(name: &str) -> NurbsCurve {
    match name {
        // One cubic held in four spans: over a single span the referee's
        // adaptive area rule settles 1.4e-5 away from the surface's area.
        "bend" => [0.25, 0.5, 0.75].iter().fold(
            bezier(
                [(-0.3, -0.2), (-0.1, 0.3), (0.1, -0.3), (0.3, 0.2)]
                    .map(|(x, y)| Vec3::new(x, y, 0.))
                    .to_vec(),
                None,
            ),
            |c, &t| c.insert_knot(t).unwrap(),
        ),
        "arc" => bezier(
            vec![Vec3::ZERO, Vec3::Y * 0.5, Vec3::new(0.5, 0.5, 0.)],
            Some(vec![1., FRAC_1_SQRT_2, 1.]),
        ),
        "ring" => NurbsCurve::conic(Vec3::ZERO, Vec3::X * 0.4, Vec3::Y * 0.3).unwrap(),
        _ => unreachable!(),
    }
}
/// A C2 cubic through a ten-sided control polygon.
fn spline(heights: [f64; 10]) -> NurbsCurve {
    let r = [6., 5.2, 4.6, 5., 5.8, 6.2, 5.6, 4.8, 4.4, 5.4];
    let point = |i: usize| {
        let a = TAU * i as f64 / 10.;
        Vec3::new(1.2 * r[i] * a.cos(), r[i] * a.sin(), heights[i])
    };
    let knots = (0..17).map(|i| (i as f64 - 3.) / 10.).collect();
    let points = (0..13).map(|i| point(i % 10)).collect();
    NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None)
        .unwrap()
        .with_periodic(true)
        .unwrap()
}
/// Lines and quarter arcs joined with one tangent and one speed, from the
/// middle of the right side. Radius zero leaves four corners.
fn rounded(a: f64, b: f64, r: f64) -> NurbsCurve {
    let start = Vec3::X * a;
    let (mut points, mut weights, mut values) = (vec![start], vec![1.], vec![0.]);
    let mut to = |mid: Vec3, w: f64, end: Vec3, span: f64| {
        points.extend([mid, end]);
        weights.extend([w, 1.]);
        values.push(values.last().unwrap() + span);
    };
    let corners = [(a, b), (-a, b), (-a, -b), (a, -b)].map(|(x, y)| Vec3::new(x, y, 0.));
    let along = [Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X];
    let mut at = start;
    for k in 0..4 {
        let stop = corners[k] - along[k] * r;
        to((at + stop) * 0.5, 1., stop, at.distance(stop));
        at = corners[k] + along[(k + 1) % 4] * r;
        if r > 0. {
            to(corners[k], FRAC_1_SQRT_2, at, 2_f64.sqrt() * r);
        }
    }
    to((at + start) * 0.5, 1., start, at.distance(start));
    let last = values.len() - 1;
    let repeats: Vec<_> = (0..=last)
        .map(|i| if i == 0 || i == last { 3 } else { 2 })
        .collect();
    let knots = KnotVector::from_distinct(&values, &repeats).unwrap();
    NurbsCurve::new(2, knots, points, Some(weights)).unwrap()
}
/// The path in its pose, and its full parameter range.
fn path(name: &str, t: &Transform) -> (Curve, f64, f64) {
    let spun = |c: NurbsCurve| {
        let d = c.domain();
        (Curve::from(c.transformed(t)), d.low, d.high)
    };
    match name {
        "circle" => {
            let c = Circle::new(Vec3::ZERO, Vec3::Z, Vec3::X, 6.).unwrap();
            (c.transformed(t).into(), 0., TAU)
        }
        "ellipse" => {
            let c = Ellipse::new(Vec3::ZERO, Vec3::Z, Vec3::X, 6., 4.).unwrap();
            (c.transformed(t).into(), 0., TAU)
        }
        "spline" => spun(spline([0.; 10])),
        "spatial" => spun(spline(HEIGHTS)),
        "rounded" => spun(rounded(6., 4., 1.5)),
        "tight" => spun(rounded(6., 4., 0.3)),
        "corners" => spun(rounded(6., 4., 0.)),
        _ => unreachable!(),
    }
}
fn pose(frame: (f64, bool, bool)) -> Transform {
    let (rows, offset) = if frame.2 {
        (
            [(2., -1., 2.), (2., 2., -1.), (-1., 2., 2.)].map(|(x, y, z)| Vec3::new(x, y, z) / 3.),
            Vec3::new(2.7, -1.3, 0.8),
        )
    } else {
        ([Vec3::X, Vec3::Y, Vec3::Z], Vec3::ZERO)
    };
    Transform::from_parts(rows, frame.0, offset).unwrap()
}
/// Both halves of a Bernstein law.
fn halves(law: &[f64]) -> [Vec<f64>; 2] {
    let (mut row, mut low, mut high) = (law.to_vec(), vec![], vec![]);
    while let (Some(a), Some(b)) = (row.first(), row.last()) {
        low.push(*a);
        high.push(*b);
        row = row.windows(2).map(|p| (p[0] + p[1]) / 2.).collect();
    }
    high.reverse();
    [low, high]
}
fn counts(b: &Body) -> [usize; 3] {
    [b.faces().count(), b.edges().count(), b.vertices().count()]
}
/// Exports, then reads back natively: topology and area.
fn exchange(body: &Body, out: &Path, stem: &str) -> Result<(), Box<dyn std::error::Error>> {
    let area = mass_properties(body)?.area;
    let same = |read: Vec<Body>| -> Result<(), Box<dyn std::error::Error>> {
        let [read] = &read[..] else {
            return Err("readback body count".into());
        };
        let bad = !openkernel_topo::check(read).is_empty() || counts(read) != counts(body);
        if bad || (mass_properties(read)?.area / area - 1.).abs() >= 1e-7 {
            return Err(format!("readback {:?} against {:?}", counts(read), counts(body)).into());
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
/// One JSON object for an outcome, whatever it is.
fn record(out: &Path, stem: &str, head: &str, result: &Result<Body, ModelError>) -> String {
    let mut row = format!("{{\"stem\":{stem:?},{head}");
    match result {
        Err(e) => write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string()).unwrap(),
        Ok(body) => {
            let problems = openkernel_topo::check(body).len();
            // Two-face workarounds are described by their counts and area only.
            let exchange = (counts(body)[0] == 1)
                .then(|| exchange(body, out, stem).err())
                .flatten()
                .map(|e| e.to_string());
            write!(
                row,
                ",\"accepted\":true,\"problems\":{problems},\"counts\":{:?},\"native_area\":{},\"exchange_error\":{}",
                counts(body),
                mass_properties(body).unwrap().area,
                exchange.map_or("null".into(), |e| format!("{e:?}"))
            )
            .unwrap();
            if counts(body)[0] == 1 {
                let face = body.faces().next().unwrap();
                let support = body.surface(body.face(face).surface.unwrap());
                let Surface::Nurbs(s) = support.def.as_basic().unwrap() else {
                    panic!("spline support")
                };
                let (u, v) = (s.u_domain(), s.v_domain());
                write!(
                    row,
                    ",\"degrees\":{:?},\"controls\":{:?},\"periodic\":{:?},\"domain\":{:?}",
                    [s.u_degree(), s.v_degree()],
                    [s.counts().0, s.counts().1],
                    [s.is_periodic().0, s.is_periodic().1],
                    [u.low, u.high, v.low, v.high]
                )
                .unwrap();
                let mut samples = String::from("[");
                for i in 0..=64 {
                    for j in 0..=64 {
                        let p = s.point(u.at(i as f64 / 64.), v.at(j as f64 / 64.));
                        let comma = if i + j == 0 { "" } else { "," };
                        write!(samples, "{comma}[{},{},{}]", p.x, p.y, p.z).unwrap();
                    }
                }
                std::fs::write(out.join(format!("{stem}.samples.json")), samples + "]").unwrap();
            }
        }
    }
    row + "}"
}
struct Case {
    kind: &'static str,
    path: &'static str,
    profile: &'static str,
    twist: Vec<f64>,
    scale: Vec<f64>,
    frame: (f64, bool, bool),
}
fn run(case: &Case, out: &Path) -> Vec<String> {
    let t = pose(case.frame);
    let (scale, reverse, posed) = case.frame;
    let size = Transform::scaling(Vec3::ZERO, scale).unwrap();
    let section = profile(case.profile).transformed(&size);
    let (curve, low, high) = path(case.path, &t);
    let law = case.twist.len() > 1 || case.scale.len() > 1;
    let base = format!(
        "{}{}-{}-{scale}-{reverse}-{posed}",
        case.path,
        if law { "-laws" } else { "" },
        case.profile
    );
    let head = |kind: &str, part: [f64; 2]| {
        format!(
            "\"kind\":{kind:?},\"part\":{part:?},\"path\":{:?},\"profile\":{:?},\"twist\":{:?},\"law\":{:?},\"scale\":{scale},\"reverse\":{reverse},\"pose\":{posed}",
            case.path, case.profile, case.twist, case.scale
        )
    };
    let sweep = |a: f64, b: f64, twist: Vec<f64>, law: Vec<f64>| {
        let options = SheetSweepOptions {
            twist,
            scale: law,
            x_axis: t.vector(Vec3::Z).normalized().unwrap(),
            tolerance: TOLERANCE * scale,
        };
        sweep_sheet(&section, &curve, a, b, &options)
    };
    let (from, to) = if reverse { (high, low) } else { (low, high) };
    let whole = sweep(from, to, case.twist.clone(), case.scale.clone());
    if case.kind != "target" {
        let twist = case.twist.last().unwrap();
        let stem = format!(
            "{}-{base}-{twist:.2}-{}",
            case.kind,
            case.scale.last().unwrap()
        );
        return vec![record(out, &stem, &head(case.kind, [0., 1.]), &whole)];
    }
    let mut rows = vec![record(
        out,
        &format!("{base}-whole"),
        &head("target", [0., 1.]),
        &whole,
    )];
    let rounded = case.path == "rounded";
    if rounded {
        // The controls: one open sweep to every line and arc.
        // Ends are the path's own knots: an end one rounding away from a knot
        // leaves the published open sweep a sliver span with a reversed tangent.
        let mut at = curve.breaks().0;
        at.extend([low, high]);
        at.sort_by(f64::total_cmp);
        at.dedup();
        if reverse {
            at.reverse();
        }
        for (i, p) in at.windows(2).enumerate() {
            let part = sweep(p[0], p[1], vec![0.], vec![1.]);
            let range = [p[0], p[1]].map(|t| (t - from) / (to - from));
            rows.push(record(
                out,
                &format!("{base}-piece{i}"),
                &head("part", range),
                &part,
            ));
        }
        if scale != 1. {
            return rows;
        }
    }
    let middle = (from + to) / 2.;
    let ([t0, t1], [s0, s1]) = (halves(&case.twist), halves(&case.scale));
    let parts = [sweep(from, middle, t0, s0), sweep(middle, to, t1, s1)];
    // Across the curvature jumps of a rounded path: measured, not a control.
    let kind = if rounded { "kinked" } else { "part" };
    for (part, (name, range)) in (parts.iter()).zip([("first", [0., 0.5]), ("second", [0.5, 1.])]) {
        rows.push(record(
            out,
            &format!("{base}-{name}"),
            &head(kind, range),
            part,
        ));
    }
    // The present workaround; one scale is enough to describe it.
    if let ([Ok(a), Ok(b)], true) = (&parts, scale == 1.) {
        let sewn = sew_sheets(&[a, b]);
        rows.push(record(
            out,
            &format!("{base}-sewn"),
            &head("sewn", [0., 1.]),
            &sewn,
        ));
    }
    if case.path == "circle" {
        // Profile x along the axis and y outwards, or inwards when reversed.
        let side = if reverse { -1. } else { 1. };
        let points = section.points().iter();
        let points = points
            .map(|p| t.point(Vec3::new(6. + side * p.y / scale, 0., p.x / scale)))
            .collect();
        let weights = section.weights().map(<[f64]>::to_vec);
        let meridian =
            NurbsCurve::new(section.degree(), section.knots().clone(), points, weights).unwrap();
        let axis = t.vector(Vec3::Z).normalized().unwrap();
        let ring = revolved_sheet(&meridian, t.point(Vec3::ZERO), axis);
        rows.push(record(
            out,
            &format!("{base}-revolved"),
            &head("revolved", [0., 1.]),
            &ring,
        ));
    }
    rows
}
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let case = |kind, path, profile, twist: &[f64], scale: &[f64], frame| Case {
        kind,
        path,
        profile,
        twist: twist.to_vec(),
        scale: scale.to_vec(),
        frame,
    };
    let mut cases = Vec::new();
    for frame in FRAMES {
        for path in ["circle", "ellipse", "spline", "rounded", "spatial"] {
            for profile in ["bend", "arc"] {
                cases.push(case("target", path, profile, &[0.], &[1.], frame));
            }
        }
        cases.push(case("target", "ellipse", "bend", &TWIST, &SCALE, frame));
    }
    // No smooth ring exists: these must stay refused. "tight" bends inside
    // the reach of its profile, which points inwards on the reversed path.
    let (plain, inward) = (FRAMES[2], (1., true, false));
    for (path, profile, twist, scale, frame) in [
        ("corners", "bend", &[0.][..], &[1.][..], plain),
        ("tight", "arc", &[0.], &[1.], inward),
        ("ellipse", "bend", &[0., PI / 2.], &[1.], plain),
        ("ellipse", "bend", &[0.], &[1., 1.3], plain),
    ] {
        cases.push(case("refuse", path, profile, twist, scale, frame));
    }
    // Meaning still to be decided: a half turn that maps a line to itself is
    // not included; a whole turn, and a profile that is itself closed, are.
    for (profile, twist) in [("bend", &[0., TAU][..]), ("ring", &[0.])] {
        cases.push(case(
            "open-question",
            "ellipse",
            profile,
            twist,
            &[1.],
            plain,
        ));
    }
    let (next, rows) = (
        Mutex::new(0..cases.len()),
        Mutex::new(vec![Vec::new(); cases.len()]),
    );
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some(i) = next.lock().unwrap().next() else {
                    break;
                };
                let done = run(&cases[i], &out);
                rows.lock().unwrap()[i] = done;
            });
        }
    });
    let rows = rows.into_inner().unwrap().concat();
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
    println!("Recorded {} closed path outcomes", rows.len());
}
