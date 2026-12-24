//! Points and oriented normals between the frozen gate's samples, for the 36
//! smooth rings of the frozen closed-path baseline and their 72 open halves.
//! Inputs and names are the frozen fixture's, so its files can be compared
//! byte for byte. Outcomes are recorded, never judged here.
use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve, Surface};
use openkernel_math::{Transform, Vec3};
use openkernel_model::{sweep_sheet, ModelError, SheetSweepOptions};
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
const HEIGHTS: [f64; 10] = [0., 0.5, 1., 0.3, -0.4, -0.2, 0.6, 0.9, 0., -0.5];
const TWIST: [f64; 4] = [0., 0.3, -0.3, 0.];
const SCALE: [f64; 4] = [1., 1.15, 0.85, 1.];
/// Samples each way: both ends and 47 between.
const SAMPLES: usize = 49;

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
fn between(i: usize) -> f64 {
    match i {
        0 => 0.,
        i if i == SAMPLES - 1 => 1.,
        _ => (i as f64 - 1. + 0.382) / (SAMPLES - 2) as f64,
    }
}
/// Little-endian doubles, a point and its face normal at each sample, the
/// surface's second direction running fastest.
fn save(body: &Body, out: &Path, name: &str) -> Result<(), Box<dyn Error>> {
    let problems = openkernel_topo::check(body);
    if !problems.is_empty() {
        return Err(format!("{} topology problems", problems.len()).into());
    }
    let faces: Vec<_> = body.faces().collect();
    let [face] = faces[..] else {
        return Err(format!("{} faces", faces.len()).into());
    };
    let support = body.surface(body.face(face).surface.ok_or("face without a surface")?);
    let Some(Surface::Nurbs(s)) = support.def.as_basic() else {
        return Err("spline support expected".into());
    };
    let (us, vs) = (s.u_domain(), s.v_domain());
    let mut bytes = Vec::with_capacity(SAMPLES * SAMPLES * 48);
    for i in 0..SAMPLES {
        for j in 0..SAMPLES {
            let (u, v) = (us.at(between(i)), vs.at(between(j)));
            let normal = body.face_normal(face, u, v).ok_or("no normal")?;
            for x in [s.point(u, v), normal] {
                for x in [x.x, x.y, x.z] {
                    bytes.extend(x.to_le_bytes());
                }
            }
        }
    }
    Ok(std::fs::write(out.join(format!("{name}.f64")), bytes)?)
}
/// The body itself, then what each native reader makes of its files.
fn export(body: &Body, out: &Path, stem: &str) -> Result<(), Box<dyn Error>> {
    let only = |bodies: Vec<Body>| -> Result<Body, Box<dyn Error>> {
        let [body]: [Body; 1] = bodies.try_into().map_err(|_| "readback body count")?;
        Ok(body)
    };
    save(body, out, &format!("{stem}-native"))?;
    for (label, schema) in [
        ("Ap214", openkernel_step::Schema::Ap214),
        ("Ap242", openkernel_step::Schema::Ap242),
    ] {
        let step = openkernel_step::write_text(body, schema)?;
        std::fs::write(out.join(format!("{stem}-{label}.step")), &step)?;
        let read = only(openkernel_step::read_text(&step)?)?;
        save(&read, out, &format!("{stem}-{label}"))?;
    }
    let xt = openkernel_xt::write_text(&[body], &Default::default())?;
    std::fs::write(out.join(format!("{stem}.x_t")), &xt)?;
    save(
        &only(openkernel_xt::read_text(&xt)?)?,
        out,
        &format!("{stem}-xt"),
    )
}
fn record(out: &Path, stem: &str, head: &str, result: &Result<Body, ModelError>) -> String {
    let mut row = format!("{{\"stem\":{stem:?},{head}");
    match result {
        Err(e) => write!(row, ",\"accepted\":false,\"error\":{:?}", e.to_string()).unwrap(),
        Ok(body) => {
            let fault = export(body, out, stem).err().map(|e| e.to_string());
            let fault = fault.map_or("null".into(), |e| format!("{e:?}"));
            write!(row, ",\"accepted\":true,\"export_error\":{fault}").unwrap();
        }
    }
    row + "}"
}
struct Case {
    path: &'static str,
    profile: &'static str,
    laws: bool,
    frame: (f64, bool, bool),
}
fn run(case: &Case, out: &Path) -> Vec<String> {
    let t = pose(case.frame);
    let (scale, reverse, posed) = case.frame;
    let size = Transform::scaling(Vec3::ZERO, scale).unwrap();
    let section = profile(case.profile).transformed(&size);
    let (curve, low, high) = path(case.path, &t);
    let (twist, law) = if case.laws {
        (TWIST.to_vec(), SCALE.to_vec())
    } else {
        (vec![0.], vec![1.])
    };
    let base = format!(
        "{}{}-{}-{scale}-{reverse}-{posed}",
        case.path,
        if case.laws { "-laws" } else { "" },
        case.profile
    );
    let sweep = |name: &str, kind: &str, part: [f64; 2], ends: [f64; 2], laws: [Vec<f64>; 2]| {
        let head = format!(
            "\"kind\":{kind:?},\"part\":{part:?},\"path\":{:?},\"profile\":{:?},\"twist\":{twist:?},\"law\":{law:?},\"scale\":{scale},\"reverse\":{reverse},\"pose\":{posed}",
            case.path, case.profile
        );
        let [twist, scale_law] = laws;
        let options = SheetSweepOptions {
            twist,
            scale: scale_law,
            x_axis: t.vector(Vec3::Z).normalized().unwrap(),
            tolerance: TOLERANCE * scale,
        };
        let body = sweep_sheet(&section, &curve, ends[0], ends[1], &options);
        record(out, &format!("{base}-{name}"), &head, &body)
    };
    let (from, to) = if reverse { (high, low) } else { (low, high) };
    let middle = (from + to) / 2.;
    let ([t0, t1], [s0, s1]) = (halves(&twist), halves(&law));
    let whole = [twist.clone(), law.clone()];
    vec![
        sweep("whole", "target", [0., 1.], [from, to], whole),
        sweep("first", "part", [0., 0.5], [from, middle], [t0, s0]),
        sweep("second", "part", [0.5, 1.], [middle, to], [t1, s1]),
    ]
}
fn main() {
    let out = std::path::PathBuf::from(std::env::args().nth(1).expect("output directory"));
    std::fs::create_dir_all(&out).unwrap();
    let mut cases = Vec::new();
    for frame in FRAMES {
        let mut add = |path, profile, laws| {
            cases.push(Case {
                path,
                profile,
                laws,
                frame,
            })
        };
        for path in ["circle", "ellipse", "spline", "spatial"] {
            for profile in ["bend", "arc"] {
                add(path, profile, false);
            }
        }
        add("ellipse", "bend", true);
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
    println!("Recorded {} outcomes between samples", rows.len());
}
