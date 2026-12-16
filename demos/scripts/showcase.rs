use openkernel_geom::{Circle, Curve, Ellipse, KnotVector, NurbsCurve};
use openkernel_math::{Frame, Vec3};
use openkernel_model::*;
use std::{f64::consts::PI, fs, time::Instant};
fn cyl(p: Vec3, n: Vec3, r: f64, h: f64) -> Body {
    cylinder(&Frame::from_z(p, n).unwrap(), r, h).unwrap()
}
fn ellipse(p: Vec3, n: Vec3, x: Vec3, a: f64, b: f64) -> Curve {
    Ellipse::new(p, n, x, a, b).unwrap().into()
}
fn ring(r: f64, h: f64) -> Body {
    subtract(
        &cyl(Vec3::ZERO, Vec3::Z, r, h),
        &cyl(-Vec3::Z, Vec3::Z, r * 0.36, h + 2.),
    )
    .unwrap()
}
fn build(kind: &str, notes: &mut Vec<String>) -> Vec<Body> {
    match kind {
        "blisk" => {
            let hub = ring(28., 14.);
            let edges: Vec<_> = hub.edges().collect();
            let hub = blend_edges(&hub, &edges, 1.2).unwrap_or_else(|e| {
                notes.push(format!("Hub edge blend rejected: {e:?}"));
                hub
            });
            let mut result = vec![hub];
            for i in 0..32 {
                let a = i as f64 * 2. * PI / 32.;
                let radial = Vec3::new(a.cos(), a.sin(), 0.);
                let tangent = Vec3::Z.cross(radial);
                let sections: Vec<_> = (0..7)
                    .map(|j| {
                        let t = j as f64 / 6.;
                        let twist = -0.6 + 1.05 * t;
                        let x = tangent * twist.cos() + Vec3::Z * twist.sin();
                        {
                            let c = radial * (26. + 40. * t)
                                + Vec3::Z * (7. + 6. * t * t)
                                + tangent * (6. * t * t);
                            let y = radial.cross(x);
                            let points = (0..35)
                                .map(|k| {
                                    let a = 2. * PI * ((k + 31) % 32) as f64 / 32.;
                                    c + x * ((3. + 2. * t) * a.cos())
                                        + y * ((1.0 - 0.4 * t) * a.sin() + 2. * a.sin().powi(2))
                                })
                                .collect();
                            Curve::Nurbs(
                                NurbsCurve::new(
                                    3,
                                    KnotVector::new((0..39).map(|k| k as f64 - 3.).collect())
                                        .unwrap(),
                                    points,
                                    None,
                                )
                                .unwrap(),
                            )
                        }
                    })
                    .collect();
                result.push(
                    loft(
                        &sections,
                        &LoftOptions {
                            align: false,
                            ..Default::default()
                        },
                    )
                    .unwrap(),
                );
            }
            notes.push("32 twisted cambered cubic blade lofts plus rounded hub; separate overlapping bodies, not a fused blisk. Smooth airfoil-like sections are not a validated aerodynamic design. Blade-to-hub fillets are not implemented in this recipe.".into());
            result
        }
        "ergonomic" => {
            let sections: Vec<_> = (0..9)
                .map(|j| {
                    let t = j as f64 / 8.;
                    let a = 13. + 13. * (PI * t).sin();
                    ellipse(
                        Vec3::new((t - 0.5) * 120., 0., 5. * (PI * t).sin()),
                        Vec3::X,
                        Vec3::Y,
                        a,
                        9. + 8. * (PI * t).sin(),
                    )
                })
                .collect();
            let body = loft(&sections, &LoftOptions::default()).unwrap();
            let edge = body.edges().next().unwrap();
            let body = match blend_variable(&body, edge, [1., 2.]) {
                Ok(b) => b,
                Err(e) => {
                    notes.push(format!(
                        "Variable end-edge blend rejected: {e:?}; no variable fillet is claimed."
                    ));
                    body
                }
            };
            let open: Vec<_> = body
                .faces()
                .filter(|&f| body.face_normal(f, 0., 0.) == Some(Vec3::X))
                .collect();
            assert_eq!(open.len(), 1);
            match hollow(&body, 1.4, &open) {
                Ok(b) => {
                    notes.push("1.4 mm shell from an organic loft, with one end opened. No mouse split-line or ergonomic validation.".into());
                    vec![b]
                }
                Err(e) => {
                    notes.push(format!("Organic shelling rejected: {e:?}. Display is a closed ergonomic loft, not a shelled mouse. Variable fillets not applied."));
                    vec![body]
                }
            }
        }
        "spring" => {
            let turns = 7.;
            let sections: Vec<_> = (0..113)
                .map(|j| {
                    let t = j as f64 / 112.;
                    let a = t * turns * 2. * PI;
                    let p = Vec3::new(20. * a.cos(), 20. * a.sin(), t * 80. - 40.);
                    let normal = Vec3::new(-20. * a.sin(), 20. * a.cos(), 80. / (turns * 2. * PI))
                        .normalized()
                        .unwrap();
                    Circle::new(p, normal, Vec3::new(a.cos(), a.sin(), 0.), 2.5)
                        .unwrap()
                        .into()
                })
                .collect();
            notes.push("Cubic loft through 113 circular stations on a helix; a sampled helical tube, not an exact analytic helix. End coils are not ground.".into());
            vec![loft(
                &sections,
                &LoftOptions {
                    align: false,
                    ..Default::default()
                },
            )
            .unwrap()]
        }
        "gears" => {
            let mut bodies = vec![];
            for (z, cx, phase) in [(32, -32., 0.), (20, 20., PI / 20.)] {
                let rp = z as f64;
                let rb = rp * 20_f64.to_radians().cos();
                let ra = rp + 2.;
                let rf = rp - 2.5;
                let inv = |r: f64| {
                    let t = ((r / rb).powi(2) - 1.).max(0.).sqrt();
                    t - t.atan()
                };
                let half = PI / (2. * z as f64);
                let mut pts = vec![];
                for i in 0..z {
                    let a = i as f64 * 2. * PI / z as f64 + phase;
                    let mut polar = |r: f64, angle: f64| {
                        pts.push(Vec3::new(cx + r * angle.cos(), r * angle.sin(), 0.))
                    };
                    polar(rf, a - PI / z as f64);
                    polar(rf, a - half - inv(rp));
                    for k in 0..9 {
                        let r = rb + (ra - rb) * k as f64 / 8.;
                        polar(r, a - half - inv(rp) + inv(r));
                    }
                    for k in (0..9).rev() {
                        let r = rb + (ra - rb) * k as f64 / 8.;
                        polar(r, a + half + inv(rp) - inv(r));
                    }
                    polar(rf, a + half + inv(rp));
                }
                let body =
                    extrude(&Profile::polygon(Vec3::Z, &pts).unwrap(), Vec3::Z * 12.).unwrap();
                bodies
                    .push(subtract(&body, &cyl(Vec3::new(cx, 0., -1.), Vec3::Z, 6., 14.)).unwrap());
            }
            notes.push("32/20 tooth pair; 20-degree involute flanks sampled into polygonal profiles, extruded and bored by the kernel. Separate bodies; no contact or strength validation.".into());
            bodies
        }
        "exchanger" => {
            let mut bodies = vec![];
            for layer in 0..7 {
                for row in 0..12 {
                    let y = (row as f64 - 5.5) * 5.;
                    let z = (layer as f64 - 3.) * 7.;
                    let body = subtract(
                        &cyl(Vec3::new(-40., y, z), Vec3::X, 1.8, 80.),
                        &cyl(Vec3::new(-41., y, z), Vec3::X, 1.25, 82.),
                    )
                    .unwrap();
                    bodies.push(body);
                }
            }
            for k in 0..13 {
                let p = Vec3::new(-36. + k as f64 * 6., 0., -24.);
                let fin = block(&Frame::from_z(p, Vec3::Z).unwrap(), 0.7, 65., 48.).unwrap();
                bodies.push(fin);
            }
            notes.push("84 genuinely hollow tubes and 13 planar fins. Multi-body illustrative exchanger; fin penetrations overlap tubes, no fused or fluid-domain claim.".into());
            bodies
        }
        "manifold" => {
            let mut b = sphere(&Frame::world(), 18.).unwrap();
            for n in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z] {
                b = unite(&b, &cyl(n * 10., n, 11., 30.)).unwrap();
            }
            for n in [Vec3::X, Vec3::Y, Vec3::Z] {
                b = subtract(&b, &cyl(-n * 50., n, 7., 100.)).unwrap();
            }
            let edges: Vec<_> = b.edges().collect();
            match blend_edges(&b,&edges,1.2){Ok(v)=>b=v,Err(e)=>notes.push(format!("Junction fillet network rejected: {e:?}. Spherical collector has sharp pipe intersections."))}
            let mut out = vec![b];
            for n in [Vec3::X, -Vec3::X, Vec3::Y, -Vec3::Y, Vec3::Z] {
                let mut f = subtract(&cyl(n * 36., n, 17., 5.), &cyl(n * 35., n, 7., 7.)).unwrap();
                let u = if n.dot(Vec3::Z).abs() > 0.9 {
                    Vec3::X
                } else {
                    Vec3::Z
                };
                let v = n.cross(u);
                for j in 0..6 {
                    let a = j as f64 * PI / 3.;
                    f = subtract(
                        &f,
                        &cyl(n * 35. + (u * a.cos() + v * a.sin()) * 13.5, n, 1.4, 7.),
                    )
                    .unwrap();
                }
                out.push(f);
            }
            notes.push("Boolean-unioned and bored five-way collector plus five separate drilled flanges. Flanges overlap pipe ends; assembly is not fused.".into());
            out
        }
        "gearbox" => {
            let blank = block(&Frame::world(), 105., 80., 40.).unwrap();
            let edges: Vec<_> = blank
                .edges()
                .filter(|&e| {
                    let [a, b] = blank.edge_ends(e).unwrap();
                    (blank.position(a) - blank.position(b))
                        .cross(Vec3::Z)
                        .norm()
                        < 1e-8
                })
                .collect();
            let blank = blend_edges(&blank, &edges, 7.).unwrap();
            let lid: Vec<_> = blank
                .faces()
                .filter(|&f| blank.face_normal(f, 0., 0.) == Some(Vec3::Z))
                .collect();
            let mut b = hollow(&blank, 3., &lid).unwrap();
            for x in [-40., 40.] {
                for y in [-28., 28.] {
                    let boss = cyl(Vec3::new(x, y, 2.), Vec3::Z, 7., 30.);
                    b = unite(&b, &boss).unwrap();
                    b = subtract(&b, &cyl(Vec3::new(x, y, -1.), Vec3::Z, 3., 36.)).unwrap();
                }
            }
            let mut out = vec![b];
            for i in -5..=5 {
                for sign in [-1., 1.] {
                    let p = Vec3::new(i as f64 * 8., sign * 41., 3.);
                    out.push(block(&Frame::from_z(p, Vec3::Z).unwrap(), 2., 9., 27.).unwrap());
                }
            }
            notes.push("Rounded 3 mm shelled housing with unioned bored bosses and 22 separate exterior ribs. Drafts and intersecting rib-root fillet networks are not applied.".into());
            out
        }
        _ => panic!("unknown"),
    }
}
fn main() {
    let args: Vec<_> = std::env::args().collect();
    let kind = &args[1];
    let dir = std::path::Path::new(&args[2]);
    let mut notes = vec![];
    let start = Instant::now();
    let bodies = build(kind, &mut notes);
    let build_ms = start.elapsed().as_secs_f64() * 1000.;
    let mut faces = 0;
    let mut edges = 0;
    let mut vertices = 0;
    for b in &bodies {
        assert!(openkernel_topo::check(b).is_empty());
        let c = b.census();
        faces += c.faces;
        edges += c.edges;
        vertices += c.vertices;
    }
    let start = Instant::now();
    let mut points = vec![];
    let mut triangles = vec![];
    let mut normals = vec![];
    for b in &bodies {
        let m = tessellate(b, &FacetOptions::new(0.15, 0.18)).unwrap();
        assert!(m.is_closed(), "open mesh");
        let offset = points.len() as u32;
        points.extend(m.points.iter().map(|p| [p.x, p.y, p.z]));
        triangles.extend(m.triangles.iter().map(|t| t.map(|i| i + offset)));
        normals.extend(m.normals.iter().map(|ns| ns.map(|n| [n.x, n.y, n.z])));
    }
    let mesh_ms = start.elapsed().as_secs_f64() * 1000.;
    fs::write(
        dir.join(format!("{kind}.json")),
        format!("{{\"points\":{points:?},\"triangles\":{triangles:?},\"normals\":{normals:?}}}"),
    )
    .unwrap();
    println!("{{\"id\":{kind:?},\"bodies\":{},\"faces\":{faces},\"edges\":{edges},\"vertices\":{vertices},\"triangles\":{},\"buildMs\":{build_ms},\"meshMs\":{mesh_ms},\"notes\":{notes:?}}}",bodies.len(),triangles.len());
}
