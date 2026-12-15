//! Fixed public fixtures for onshape-referee. Read returned Parasolid text on stdin.
use openkernel_math::{Frame, Point3, Vec3};
use openkernel_model::{blend_edges, boolean, chamfer_edges, extrude, hollow, BooleanOp};
use openkernel_model::{block, cone, cylinder, mass_properties, sphere, torus};
use openkernel_model::{Profile, ProfileSide};
use openkernel_topo::{check, Body};
use openkernel_xt as xt;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

fn describe(body: &Body) -> Result<()> {
    if !check(body).is_empty() {
        return Err("invalid body".into());
    }
    let c = body.census();
    let m = mass_properties(body)?;
    let p = m.centre;
    print!(
        "[{},{},{},{},{},{},{},{}",
        c.faces, c.edges, c.vertices, m.volume, m.area, p.x, p.y, p.z
    );
    for value in m.inertia.into_iter().flatten() {
        print!(",{value}");
    }
    println!("]");
    Ok(())
}

fn build(name: Option<&str>) -> Result<Body> {
    let f = Frame::world();
    let body = match name {
        Some("block") => block(&f, 0.04, 0.03, 0.02)?,
        Some("sphere") => sphere(&f, 0.015)?,
        Some("cylinder") => cylinder(&f, 0.01, 0.05)?,
        Some("spline") => {
            use openkernel_geom::{Circle, Curve};
            let sections = [0., 0.05]
                .map(|z| Curve::Circle(Circle::new(z * Vec3::Z, Vec3::Z, Vec3::X, 0.01).unwrap()));
            openkernel_model::loft(&sections, &Default::default())?
        }
        Some("cone") => cone(&f, 0.02, 0.01, 0.03)?,
        Some("sector") => {
            use openkernel_model::{revolve_through, Profile};
            let profile = Profile::polygon(
                -Vec3::Y,
                &[
                    Vec3::ZERO,
                    0.02 * Vec3::X,
                    Vec3::new(0.01, 0., 0.03),
                    0.03 * Vec3::Z,
                ],
            )?;
            revolve_through(&profile, Vec3::ZERO, Vec3::Z, 120_f64.to_radians())?
        }
        Some("tilted") => {
            let tilted = Frame::from_z(Vec3::new(-0.01, 0.02, 0.005), Vec3::new(3., -4., 12.))
                .ok_or("invalid axis")?;
            cone(&tilted, 0.011, 0., 0.039)?
        }
        Some("torus") => torus(&f, 0.03, 0.005)?,
        Some("chamfer") => {
            let blank = cylinder(&f, 0.02, 0.03)?;
            chamfer_edges(&blank, &blank.edges().collect::<Vec<_>>(), 0.002)?
        }
        Some("bore") => {
            let plate = block(&f, 0.06, 0.04, 0.01)?;
            let tool = cylinder(&Frame::at(Vec3::new(0.01, 0.005, -0.005)), 0.005, 0.02)?;
            boolean(&plate, &tool, BooleanOp::Subtract, &Default::default())?
        }
        Some(name @ ("variable" | "vertexblend" | "rolledtray")) => {
            let blank = block(&f, 0.04, 0.03, 0.02)?;
            let edge = blank
                .edges()
                .find(|&e| {
                    let [a, b] = blank.edge_ends(e).unwrap().map(|v| blank.position(v));
                    (a.z - b.z).abs() > 0.019
                })
                .ok_or("vertical edge")?;
            match name {
                "variable" => openkernel_model::blend_variable(&blank, edge, [0.003, 0.006])?,
                "vertexblend" => openkernel_model::blend_vertex(
                    &blank,
                    blank.edge_ends(edge).unwrap()[0],
                    edge,
                    [0.006, 0.002],
                )?,
                _ => {
                    let rounded = blend_edges(&blank, &blank.edges().collect::<Vec<_>>(), 0.004)?;
                    let top = rounded
                        .faces()
                        .find(|&face| {
                            let surface = rounded.surface(rounded.face(face).surface.unwrap());
                            matches!(
                                surface.def.as_basic(),
                                Some(openkernel_geom::Surface::Plane(_))
                            ) && rounded.face_normal(face, 0., 0.) == Some(Vec3::Z)
                        })
                        .ok_or("top lid")?;
                    hollow(&rounded, 0.001, &[top])?
                }
            }
        }
        Some("rounded") => {
            let blank = block(&f, 0.04, 0.03, 0.02)?;
            blend_edges(&blank, &blank.edges().collect::<Vec<_>>(), 0.003)?
        }
        Some(name @ ("dbar" | "dbarcut" | "rodfoot" | "dbarbevel" | "dbarrim")) => {
            use openkernel_geom::Curve;
            let (body, direction) = if name != "rodfoot" {
                let rod = cylinder(&f, 0.01, 0.03)?;
                let cutter = block(&Frame::at(Vec3::new(0.015, 0., -0.01)), 0.02, 0.04, 0.05)?;
                (
                    boolean(&rod, &cutter, BooleanOp::Subtract, &Default::default())?,
                    Vec3::Z,
                )
            } else {
                let plate = block(&Frame::at(Vec3::new(0., 0., -0.01)), 0.04, 0.04, 0.01)?;
                let along = Frame::new(Vec3::new(-0.02, 0., 0.004), Vec3::X, Vec3::Y)?;
                let rod = cylinder(&along, 0.01, 0.04)?;
                (
                    boolean(&plate, &rod, BooleanOp::Unite, &Default::default())?,
                    Vec3::X,
                )
            };
            // The straight edges along the rod where its cylinder meets a plane.
            let edges: Vec<_> = (body.edges())
                .filter(|&e| {
                    if matches!(name, "dbarbevel" | "dbarrim") {
                        return matches!(body.edge_curve(e), Some((Curve::Circle(_), _)));
                    }
                    let straight = matches!(body.edge_curve(e),
                        Some((Curve::Line(l), _)) if l.direction.cross(direction).norm() < 1e-12);
                    let Some([a, _]) = body.edge(e).ends else {
                        return false;
                    };
                    let p = body.position(a);
                    straight && (name != "rodfoot" || (p.z.abs() < 1e-12 && p.y.abs() < 0.01))
                })
                .collect();
            match name {
                "dbarcut" | "dbarbevel" => chamfer_edges(&body, &edges, 0.002)?,
                "dbar" | "dbarrim" => blend_edges(&body, &edges, 0.002)?,
                _ => blend_edges(&body, &edges, 0.0025)?,
            }
        }
        Some(name @ ("rrplate" | "rrbevel")) => {
            // A 40 x 30 x 10 mm plate with corners rounded to 5 mm, its top
            // rim of lines and arcs rounded or chamfered at 2 mm in one call.
            let (hx, hy, round, height) = (0.02, 0.015, 0.005, 0.01);
            let (a, b) = (hx - round, hy - round);
            let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
            let arc = |to, centre| ProfileSide::Arc {
                to,
                centre,
                anticlockwise: true,
            };
            let sides = [
                ProfileSide::Line { to: p(a, -hy) },
                arc(p(hx, -b), p(a, -b)),
                ProfileSide::Line { to: p(hx, b) },
                arc(p(a, hy), p(a, b)),
                ProfileSide::Line { to: p(-a, hy) },
                arc(p(-hx, b), p(-a, b)),
                ProfileSide::Line { to: p(-hx, -b) },
                arc(p(-a, -hy), p(-a, -b)),
            ];
            let profile = Profile::new(p(-a, -hy), Vec3::Z, &sides)?;
            let body = extrude(&profile, Vec3::Z * height)?;
            let top: Vec<_> = (body.edges())
                .filter(|&e| {
                    (body.edge(e).ends).is_some_and(|ends| {
                        ends.iter()
                            .all(|&v| (body.position(v).z - height).abs() < 1e-12)
                    })
                })
                .collect();
            if name == "rrbevel" {
                chamfer_edges(&body, &top, 0.002)?
            } else {
                blend_edges(&body, &top, 0.002)?
            }
        }
        Some("ellcorner") => {
            // An L: the square [0, 40]² mm less [20, 40]², 30 mm tall, with
            // the inner edge and the two top edges at it rounded at 5 mm.
            let p = |x: f64, y: f64| Point3::new(x, y, 0.0);
            let sides = [
                (0.04, 0.),
                (0.04, 0.02),
                (0.02, 0.02),
                (0.02, 0.04),
                (0., 0.04),
                (0., 0.),
            ]
            .map(|(x, y)| ProfileSide::Line { to: p(x, y) });
            let body = extrude(&Profile::new(p(0., 0.), Vec3::Z, &sides)?, Vec3::Z * 0.03)?;
            let corner = Point3::new(0.02, 0.02, 0.03);
            let edges: Vec<_> = (body.edges())
                .filter(|&e| {
                    (body.edge(e).ends).is_some_and(|ends| {
                        ends.iter()
                            .any(|&v| body.position(v).distance(corner) < 1e-12)
                    })
                })
                .collect();
            blend_edges(&body, &edges, 0.005)?
        }
        Some("shell") => hollow(&sphere(&f, 0.02)?, 0.002, &[])?,
        Some("rims") => {
            let blank = cylinder(&f, 0.02, 0.03)?;
            blend_edges(&blank, &blank.edges().collect::<Vec<_>>(), 0.002)?
        }
        Some("offset") => openkernel_model::offset_body(&cone(&f, 0.02, 0.01, 0.03)?, 0.002)?,
        Some(name @ ("lens" | "union")) => {
            let a = sphere(&f, 0.02)?;
            let b = sphere(&Frame::at(Vec3::Z * 0.024), 0.02)?;
            let op = if name == "union" {
                BooleanOp::Unite
            } else {
                BooleanOp::Intersect
            };
            boolean(&a, &b, op, &Default::default())?
        }
        Some(name @ ("mirror" | "stair" | "imprint")) => {
            let base = block(&f, 0.04, 0.03, 0.02)?;
            match name {
                "mirror" => openkernel_model::mirror(&base, 0.02 * Vec3::X, Vec3::X)?,
                "stair" => openkernel_model::linear_pattern(&base, Vec3::new(0.03, 0.01, 0.), 3)?,
                _ => {
                    let ball = sphere(&Frame::at(Vec3::new(0.003, -0.002, 0.023)), 0.005)?;
                    openkernel_model::imprint(&base, &ball)?
                }
            }
        }
        Some(name @ ("halfcone" | "hemisphere" | "rejoined" | "cap")) => {
            use openkernel_model::{split_by_plane, unite};
            let (blank, point, normal) = match name {
                "halfcone" => (cone(&f, 0.01, 0., 0.02)?, Vec3::ZERO, Vec3::Y),
                "rejoined" => (cylinder(&f, 0.01, 0.05)?, Vec3::ZERO, Vec3::X),
                "cap" => {
                    let normal = Vec3::new(1., 2., 2.) / 3.;
                    (sphere(&f, 0.02)?, 0.01 * normal, normal)
                }
                _ => (sphere(&f, 0.015)?, Vec3::ZERO, Vec3::Y),
            };
            let cut = split_by_plane(&blank, point, normal)?;
            let above = cut.above.ok_or("missing upper part")?;
            if name == "rejoined" {
                unite(&above, &cut.below.ok_or("missing lower part")?)?
            } else {
                above
            }
        }
        _ => return Err("unknown fixture".into()),
    };
    Ok(body)
}

fn main() -> Result<()> {
    let mut args = std::env::args().skip(1);
    let name = args.next();
    match name.as_deref() {
        Some("read-cut") => {
            let (body, p) =
                openkernel_step::read_plane_cut(&std::io::read_to_string(std::io::stdin())?)?;
            let cut = openkernel_model::split_by_plane(&body, p.point, p.normal)?
                .below
                .ok_or("empty cut")?;
            return describe(&cut);
        }
        Some("read-step") => {
            let parts = openkernel_step::read_text(&std::io::read_to_string(std::io::stdin())?)?;
            let [body] = parts.as_slice() else {
                return Err("expected one STEP body".into());
            };
            return describe(body);
        }
        Some("read") => {
            let parts =
                xt::read_with_vertex_loop_attributes(&std::io::read_to_string(std::io::stdin())?)?;
            let [(body, _)] = parts.as_slice() else {
                return Err("expected one exported body".into());
            };
            return describe(body);
        }
        Some("timings") => {
            let fixture = args.next().ok_or("expected fixture name")?;
            for _ in 0..32 {
                let start = std::time::Instant::now();
                let body = build(Some(&fixture))?;
                let elapsed = start.elapsed().as_nanos();
                print!("{elapsed} ");
                describe(&body)?;
            }
            return Ok(());
        }
        _ => (),
    }
    let body = build(name.as_deref())?;
    describe(&body)?;
    match args.next().as_deref() {
        Some("native") => (),
        Some("x_t") => print!(
            "{}",
            xt::write_text(&[&body], &xt::WriteOptions::default())?
        ),
        Some(mode @ ("ap242-pmi" | "ap242-profile")) if name.as_deref() == Some("cylinder") => {
            use openkernel_step::{FormKind, FormTolerance};
            let specs = body
                .faces()
                .map(|face| {
                    let surface = body.surface(body.face(face).surface.unwrap());
                    let wall = matches!(
                        surface.def.as_basic(),
                        Some(openkernel_geom::Surface::Cylinder(_))
                    );
                    let (kind, magnitude) = match (mode, wall) {
                        ("ap242-profile", true) => (FormKind::Roundness, 0.00001),
                        ("ap242-profile", false) => (FormKind::SurfaceProfile, 0.00003),
                        (_, true) => (FormKind::Cylindricity, 0.00004),
                        (_, false) => (FormKind::Flatness, 0.00002),
                    };
                    FormTolerance {
                        face,
                        kind,
                        magnitude,
                    }
                })
                .collect::<Vec<_>>();
            print!("{}", openkernel_step::write_with_pmi(&body, &specs)?);
        }
        Some("ap242-datum") if name.as_deref() == Some("block") => {
            use openkernel_step::{write_with_datums, DatumKind, DatumTolerance};
            let f = body.faces().collect::<Vec<_>>();
            let parallel = DatumTolerance {
                face: f[5],
                datum_face: f[4],
                datum: 'A',
                kind: DatumKind::Parallelism,
                magnitude: 0.00002,
            };
            let perp = DatumTolerance {
                face: f[1],
                kind: DatumKind::Perpendicularity,
                magnitude: 0.00003,
                ..parallel
            };
            print!("{}", write_with_datums(&body, &[], &[parallel, perp])?);
        }
        Some("ap242-mesh") => {
            let mesh = openkernel_model::tessellate(&body, &Default::default())?;
            print!(
                "{}",
                openkernel_step::write_with_tessellation(&body, &mesh.points, &mesh.triangles)?
            );
        }
        Some(mode @ ("ap242-cut" | "step-cut")) if name.as_deref() == Some("dbarrim") => {
            use openkernel_step::{write_plane_cut, Schema};
            let rod = cylinder(&Frame::world(), 0.01, 0.03)?;
            let rounded = blend_edges(&rod, &rod.edges().collect::<Vec<_>>(), 0.002)?;
            let plane = openkernel_geom::Plane::new(Vec3::X * 0.005, Vec3::X, Vec3::Y)?;
            let schema = if mode == "ap242-cut" {
                Schema::Ap242
            } else {
                Schema::Ap214
            };
            print!("{}", write_plane_cut(&rounded, plane, schema)?);
        }
        Some("ap242") => print!(
            "{}",
            openkernel_step::write_text(&body, openkernel_step::Schema::Ap242)?
        ),
        Some("step") => print!(
            "{}",
            openkernel_step::write_text(&body, openkernel_step::Schema::Ap214)?
        ),
        _ => return Err("unknown format".into()),
    }
    Ok(())
}
