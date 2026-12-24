//! Supplement to the frozen closed-path baseline: per-face and per-edge native
//! data of rings along a rounded path, which its samples leave out for bodies
//! of several faces. Controls are real kernel bodies: one open sweep to every
//! line and arc, sewn. Halves that cross the curvature jumps are a negative.
//! The published solid sweep round the non-planar path shows its closing rule.
//! Outcomes are recorded, never judged here.
use openkernel_geom::{Curve, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{
    mass_properties, sew_sheets, sweep_along, sweep_sheet, ModelError, SheetSweepOptions,
    SweepOptions,
};
use openkernel_topo::Body;
use std::{
    error::Error,
    f64::consts::{FRAC_1_SQRT_2, TAU},
    fmt::Write,
    path::Path,
    sync::Mutex,
};

const TOLERANCE: f64 = 1e-9;
const FRAMES: [(f64, bool, bool); 4] = [
    (0.01, false, true),
    (0.01, true, false),
    (1., false, false),
    (1., true, true),
];

fn bezier(points: Vec<Vec3>, weights: Option<Vec<f64>>) -> NurbsCurve {
    let d = points.len() - 1;
    NurbsCurve::new(d, KnotVector::bezier(d, 0., 1.).unwrap(), points, weights).unwrap()
}
fn profile(name: &str) -> NurbsCurve {
    if name == "arc" {
        return bezier(
            vec![Vec3::ZERO, Vec3::Y * 0.5, Vec3::new(0.5, 0.5, 0.)],
            Some(vec![1., FRAC_1_SQRT_2, 1.]),
        );
    }
    let s = [(-0.3, -0.2), (-0.1, 0.3), (0.1, -0.3), (0.3, 0.2)];
    let s = bezier(s.map(|(x, y)| Vec3::new(x, y, 0.)).to_vec(), None);
    [0.25, 0.5, 0.75]
        .iter()
        .fold(s, |c, &t| c.insert_knot(t).unwrap())
}
/// The frozen rounded rectangle: half sizes 6 and 4, corner radius 1.5.
fn rounded() -> NurbsCurve {
    let (a, b, r) = (6., 4., 1.5);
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
        to(corners[k], FRAC_1_SQRT_2, at, 2_f64.sqrt() * r);
    }
    to((at + start) * 0.5, 1., start, at.distance(start));
    let last = values.len() - 1;
    let repeats: Vec<_> = (0..=last)
        .map(|i| if i == 0 || i == last { 3 } else { 2 })
        .collect();
    let knots = KnotVector::from_distinct(&values, &repeats).unwrap();
    NurbsCurve::new(2, knots, points, Some(weights)).unwrap()
}
/// The frozen non-planar path.
fn spatial() -> NurbsCurve {
    let r = [6., 5.2, 4.6, 5., 5.8, 6.2, 5.6, 4.8, 4.4, 5.4];
    let h = [0., 0.5, 1., 0.3, -0.4, -0.2, 0.6, 0.9, 0., -0.5];
    let point = |i: usize| {
        let a = TAU * i as f64 / 10.;
        Vec3::new(1.2 * r[i] * a.cos(), r[i] * a.sin(), h[i])
    };
    let knots = (0..17).map(|i| (i as f64 - 3.) / 10.).collect();
    let points = (0..13).map(|i| point(i % 10)).collect();
    NurbsCurve::new(3, KnotVector::new(knots).unwrap(), points, None)
        .unwrap()
        .with_periodic(true)
        .unwrap()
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
/// Both ends and points between that no halved span or interpolation site shares.
fn between(i: usize) -> f64 {
    match i {
        0 => 0.,
        32 => 1.,
        _ => (i as f64 - 1. + 0.382) / 31.,
    }
}
fn triples(points: impl Iterator<Item = Vec3>) -> String {
    let points: Vec<_> = points
        .map(|p| format!("[{},{},{}]", p.x, p.y, p.z))
        .collect();
    format!("[{}]", points.join(","))
}
/// Every face with points and normals on its own side; every edge with its
/// points along it, its vertices, and the faces it bounds with their senses.
fn detail(body: &Body) -> Result<String, Box<dyn Error>> {
    let ids: Vec<_> = body.faces().collect();
    let mut faces = Vec::new();
    for &id in &ids {
        let support = body.surface(body.face(id).surface.ok_or("face without a surface")?);
        let Some(Surface::Nurbs(s)) = support.def.as_basic() else {
            return Err("spline support expected".into());
        };
        let (u, v) = (s.u_domain(), s.v_domain());
        let grid: Vec<_> = (0..=32)
            .flat_map(|i| (0..=32).map(move |j| (i, j)))
            .map(|(i, j)| (u.at(between(i)), v.at(between(j))))
            .collect();
        let normals = grid
            .iter()
            .map(|&(u, v)| body.face_normal(id, u, v))
            .collect::<Option<Vec<_>>>()
            .ok_or("no normal")?;
        faces.push(format!(
            "{{\"points\":{},\"normals\":{}}}",
            triples(grid.iter().map(|&(u, v)| s.point(u, v))),
            triples(normals.into_iter())
        ));
    }
    let mut edges = Vec::new();
    for id in body.edges() {
        // The curve itself: the body's polyline steps evenly, onto the very
        // points a fitted rim goes through.
        let (curve, _) = body.edge_curve(id).ok_or("edge without a curve")?;
        let along = body.edge_interval(id).ok_or("edge without an interval")?;
        let line = (0..=32).map(|i| curve.point(along.at(between(i))));
        let uses: Vec<_> = body
            .edge(id)
            .fins
            .iter()
            .map(|&fin| {
                let fin = body.fin(fin);
                let face = body.loop_(fin.loop_id).face;
                let face = ids.iter().position(|&f| f == face).unwrap();
                format!("[{face},{}]", fin.sense.is_positive())
            })
            .collect();
        let ends = body.edge_ends(id).map_or("null".into(), |ends| {
            triples(ends.iter().map(|&v| body.position(v)))
        });
        edges.push(format!(
            "{{\"points\":{},\"ends\":{ends},\"uses\":[{}]}}",
            triples(line),
            uses.join(",")
        ));
    }
    Ok(format!(
        "{{\"area\":{},\"problems\":{},\"faces\":[{}],\"edges\":[{}]}}",
        mass_properties(body)?.area,
        openkernel_topo::check(body).len(),
        faces.join(",\n"),
        edges.join(",\n")
    ))
}
/// The body, and what each native reader makes of its files.
fn export(body: &Body, out: &Path, stem: &str) -> Result<(), Box<dyn Error>> {
    let save = |label: &str, body: &Body| -> Result<(), Box<dyn Error>> {
        std::fs::write(out.join(format!("{stem}-{label}.json")), detail(body)?)?;
        Ok(())
    };
    let only = |bodies: Vec<Body>| -> Result<Body, Box<dyn Error>> {
        let [body]: [Body; 1] = bodies.try_into().map_err(|_| "readback body count")?;
        Ok(body)
    };
    save("native", body)?;
    for (label, schema) in [
        ("Ap214", openkernel_step::Schema::Ap214),
        ("Ap242", openkernel_step::Schema::Ap242),
    ] {
        let step = openkernel_step::write_text(body, schema)?;
        std::fs::write(out.join(format!("{stem}-{label}.step")), &step)?;
        save(label, &only(openkernel_step::read_text(&step)?)?)?;
    }
    let xt = openkernel_xt::write_text(&[body], &Default::default())?;
    std::fs::write(out.join(format!("{stem}.x_t")), &xt)?;
    save("xt", &only(openkernel_xt::read_text(&xt)?)?)
}
fn record(out: &Path, stem: &str, head: &str, result: &Result<Body, ModelError>) -> String {
    let mut row = format!("{{\"stem\":{stem:?},{head}");
    match result {
        Err(e) => write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string()).unwrap(),
        Ok(body) => {
            let fault = export(body, out, stem).err().map(|e| e.to_string());
            write!(
                row,
                ",\"accepted\":true,\"counts\":{:?},\"export_error\":{}",
                [
                    body.faces().count(),
                    body.edges().count(),
                    body.vertices().count()
                ],
                fault.map_or("null".into(), |e| format!("{e:?}"))
            )
            .unwrap();
        }
    }
    row + "}"
}
/// The whole ring, the ring of nine sewn pieces and, once per size, of halves.
fn ring(out: &Path, frame: (f64, bool, bool), name: &str) -> Vec<String> {
    let mut rows = Vec::new();
    let (scale, reverse, posed) = frame;
    let t = pose(frame);
    let path = rounded();
    let (low, high) = (path.domain().low, path.domain().high);
    let curve: Curve = path.transformed(&t).into();
    let (from, to) = if reverse { (high, low) } else { (low, high) };
    let mut at = curve.breaks().0;
    at.extend([low, high]);
    at.sort_by(f64::total_cmp);
    at.dedup();
    if reverse {
        at.reverse();
    }
    let size = Transform::scaling(Vec3::ZERO, scale).unwrap();
    let section = profile(name).transformed(&size);
    let options = SheetSweepOptions {
        x_axis: t.vector(Vec3::Z).normalized().unwrap(),
        tolerance: TOLERANCE * scale,
        ..Default::default()
    };
    let sweep = |a: f64, b: f64| sweep_sheet(&section, &curve, a, b, &options);
    let sewn = |at: &[f64]| {
        let parts = at
            .windows(2)
            .map(|p| sweep(p[0], p[1]))
            .collect::<Result<Vec<_>, _>>()?;
        sew_sheets(&parts.iter().collect::<Vec<_>>())
    };
    let base = format!("rounded-{name}-{scale}-{reverse}-{posed}");
    let head = |kind: &str| {
        format!(
                    "\"kind\":{kind:?},\"profile\":{name:?},\"scale\":{scale},\"reverse\":{reverse},\"pose\":{posed}"
                )
    };
    let whole = sweep(from, to);
    rows.push(record(
        out,
        &format!("{base}-whole"),
        &head("target"),
        &whole,
    ));
    rows.push(record(
        out,
        &format!("{base}-pieces"),
        &head("pieces"),
        &sewn(&at),
    ));
    if scale == 1. {
        let halves = sewn(&[from, (from + to) / 2., to]);
        rows.push(record(
            out,
            &format!("{base}-halves"),
            &head("halves"),
            &halves,
        ));
    }
    rows
}
/// The published solid sweep of an ellipse round the non-planar path. It is
/// tried at the sheets' own tolerance and at two looser ones.
fn solid(out: &Path, reverse: bool, tolerance: f64) -> String {
    let path: Curve = spatial().into();
    let (from, to) = if reverse { (1., 0.) } else { (0., 1.) };
    let start = path.derivs(from);
    let along = (start.d1 * (to - from)).normalized().unwrap();
    let x = (Vec3::Z - along * along.z).normalized().unwrap();
    let ring = NurbsCurve::conic(start.point, x * 0.4, along.cross(x) * 0.3).unwrap();
    let options = SweepOptions { tolerance: 1e-7 };
    let solid = sweep_along(&ring.into(), &path, from, to, &options);
    let head = format!(
        "\"kind\":\"solid\",\"profile\":\"ring\",\"scale\":1,\"reverse\":{reverse},\"pose\":false,\"tolerance\":{tolerance}"
    );
    record(
        out,
        &format!("spatial-ring-{reverse}-{tolerance:e}-solid"),
        &head,
        &solid,
    )
}
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let (next, rows) = (Mutex::new(0..10), Mutex::new(vec![Vec::new(); 10]));
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| loop {
                let Some(i) = next.lock().unwrap().next() else {
                    break;
                };
                let done = if i < 8 {
                    ring(&out, FRAMES[3 - i / 2], ["bend", "arc"][i % 2])
                } else {
                    [TOLERANCE, 1e-7, 1e-6]
                        .map(|t| solid(&out, i == 9, t))
                        .to_vec()
                };
                rows.lock().unwrap()[i] = done;
            });
        }
    });
    let rows = rows.into_inner().unwrap().concat();
    std::fs::write(out.join("cases.json"), format!("[{}]\n", rows.join(",\n"))).unwrap();
    println!("Recorded {} supplementary outcomes", rows.len());
}
