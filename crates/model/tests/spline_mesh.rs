use openkernel_geom::{KnotVector, NurbsCurve, NurbsSurface, Surface};
use openkernel_math::{Frame, Vec3};
use openkernel_model::{cylinder, tessellate, Body, FacetOptions};
use openkernel_topo::{check, Sense};

fn drum(crease: bool) -> Body {
    let mut b = cylinder(&Frame::world(), 1., 2.).unwrap();
    let knots = if crease {
        KnotVector::from_distinct(&[0., 0.37, 1.], &[2, 1, 2]).unwrap()
    } else {
        KnotVector::bezier(2, 0., 1.).unwrap()
    };
    let profile = NurbsCurve::new(
        if crease { 1 } else { 2 },
        knots,
        vec![Vec3::X, Vec3::new(1.25, 0., 0.8), Vec3::new(1., 0., 2.)],
        None,
    )
    .unwrap();
    let net = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
    let wall = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
    let surface = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(wall, Some(surface), Sense::Positive);
    assert_eq!(check(&b), []);
    b
}

#[test]
fn weighted_meridians_refine_locally_across_seams() {
    for (weight, height, radius) in [0.0001, 0.001, 0.01, 1., 100., 10_000.]
        .into_iter()
        .flat_map(|weight| {
            [0.4, 1., 1.6]
                .into_iter()
                .flat_map(move |height| [0.65, 1.25].map(|radius| (weight, height, radius)))
        })
    {
        let mut body = cylinder(&Frame::world(), 1., 2.).unwrap();
        let profile = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![
                Vec3::X,
                Vec3::new(radius, 0., height),
                Vec3::new(1., 0., 2.),
            ],
            Some(vec![1., weight, 1.]),
        )
        .unwrap();
        let wall = body
            .faces()
            .find(|&f| body.face(f).loops.len() == 2)
            .unwrap();
        let net = NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap();
        let surface = body.add_surface(Surface::Nurbs(net.clone()), Sense::Positive);
        body.set_face_surface(wall, Some(surface), Sense::Positive);
        assert_eq!(check(&body), []);
        let chord = 0.002;
        let mesh = tessellate(&body, &FacetOptions::new(chord, 0.16))
            .unwrap_or_else(|e| panic!("weight {weight}, height {height}, radius {radius}: {e:?}"));
        assert!(mesh.is_closed());
        let volume = openkernel_model::mass_properties(&body).unwrap().volume;
        assert!((mesh.volume() / volume - 1.).abs() < 0.01);
        assert!(
            mesh.triangles.len() < 200_000,
            "{} triangles",
            mesh.triangles.len()
        );
        for ((triangle, &face), normals) in
            mesh.triangles.iter().zip(&mesh.faces).zip(&mesh.normals)
        {
            if face != wall {
                continue;
            }
            let p = triangle.map(|i| mesh.points[i as usize]);
            for k in 0..3 {
                let (a, b) = (normals[k], normals[(k + 1) % 3]);
                let angle = a.cross(b).norm().atan2(a.dot(b));
                assert!(
                    angle <= 0.16 + 1e-9,
                    "weight {weight}, height {height}, angle {angle}, points {p:?}"
                );
            }
            for q in [
                (p[0] + p[1] + p[2]) / 3.,
                (p[0] + p[1]) / 2.,
                (p[1] + p[2]) / 2.,
                (p[2] + p[0]) / 2.,
            ] {
                let (u, v) = net.parameters_of(q);
                let error = net.point(u, v).distance(q);
                assert!(
                    error <= chord,
                    "weight {weight}, chord error {error}, q {q:?}, uv ({u},{v}), projected {:?}",
                    net.point(u, v)
                );
            }
        }
    }
}

#[test]
fn closed_spline_band() {
    for crease in [false, true] {
        let b = drum(crease);
        let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.2)).unwrap();
        let crosses = mesh
            .triangles
            .iter()
            .filter(|t| {
                let pts = t.map(|i| mesh.points[i as usize]);
                pts.iter().any(|p| p.z < 0.8 - 1e-8) && pts.iter().any(|p| p.z > 0.8 + 1e-8)
            })
            .count();
        assert!(mesh.triangles.len() < 1100);
        let mut ridge = 0;
        for (i, triangle) in mesh.triangles.iter().enumerate() {
            let Some(Surface::Nurbs(s)) = b
                .surface(b.face(mesh.faces[i]).surface.unwrap())
                .def
                .as_basic()
            else {
                continue;
            };
            let pts = triangle.map(|j| mesh.points[j as usize]);
            let [a, b, c] = pts;
            let centre = (a + b + c) / 3.;
            for k in 0..3 {
                let j = (k + 1) % 3;
                let midpoint = (pts[k] + pts[j]) * 0.5;
                for p in [centre, midpoint] {
                    let (u, v) = s.parameters_of(p);
                    let gap = s.point(u, v).distance(p);
                    assert!(gap <= 0.005, "gap {gap} on creased={crease}");
                }
                if crease && (pts[k].z - 0.8).abs() < 1e-8 {
                    let n = mesh.normals[i][k];
                    assert!(n.z * (centre.z - 0.8) > 0.);
                    ridge += 1;
                }
            }
        }
        if crease {
            assert!(ridge > 20);
        }
        assert!(mesh.is_closed());
        if crease {
            assert_eq!(crosses, 0);
        }
    }
}

#[test]
fn folded_panel_separates_shading_at_a_shared_ridge() {
    use openkernel_geom::{Curve, NurbsDirection};
    let mut b = openkernel_model::block(&Frame::world(), 2., 2., 1.).unwrap();
    let u = NurbsDirection {
        degree: 1,
        knots: KnotVector::from_distinct(&[0., 0.37, 1.], &[2, 1, 2]).unwrap(),
        count: 3,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::bezier(1, 0., 1.).unwrap(),
        count: 2,
    };
    let points = [(-1., 1.), (-0.26, 1.25), (1., 1.)]
        .into_iter()
        .flat_map(|(x, z)| [-1., 1.].map(|y| Vec3::new(x, y, z)))
        .collect();
    let net = NurbsSurface::new(u, v, points, None).unwrap();
    for e in b.edges().collect::<Vec<_>>() {
        let [p, q] = b.edge_ends(e).unwrap().map(|v| b.position(v));
        if p.z == 1. && q.z == 1. && p.x != q.x {
            let rail = net.iso_curve(true, if p.y < 0. { 0. } else { 1. }).unwrap();
            let id = b.add_curve(
                Curve::Nurbs(rail),
                if p.x < q.x {
                    Sense::Positive
                } else {
                    Sense::Negative
                },
            );
            b.set_edge_curve(e, Some(id));
        }
    }
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(top, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.2)).unwrap();
    assert!(mesh.is_closed());
    let mut sides = [0; 2];
    for (i, t) in mesh.triangles.iter().enumerate() {
        if mesh.faces[i] != top {
            continue;
        }
        let [a, b, c] = t.map(|j| mesh.points[j as usize]);
        let n = (b - a).cross(c - a).normalized().unwrap();
        for m in mesh.normals[i] {
            assert!(n.distance(m) < 1e-7);
        }
        sides[usize::from(n.x > 0.)] += 1;
    }
    assert_eq!(sides, [2, 2]);
}

#[test]
fn ridge_ending_on_straight_edges_is_shared_with_side_faces() {
    use openkernel_geom::NurbsDirection;
    let mut b = openkernel_model::block(&Frame::world(), 2., 2., 1.).unwrap();
    let u = NurbsDirection {
        degree: 1,
        knots: KnotVector::from_distinct(&[0., 0.37, 1.], &[2, 1, 2]).unwrap(),
        count: 3,
    };
    let v = NurbsDirection {
        degree: 2,
        knots: KnotVector::bezier(2, 0., 1.).unwrap(),
        count: 3,
    };
    let points = [(-1., 1.), (-0.26, 1.5), (1., 1.)]
        .into_iter()
        .flat_map(|(x, z)| {
            [
                Vec3::new(x, -1., 1.),
                Vec3::new(x, 0., z),
                Vec3::new(x, 1., 1.),
            ]
        })
        .collect();
    let net = NurbsSurface::new(u, v, points, None).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(top, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.2)).unwrap();
    assert!(mesh.is_closed());
    for (&face, t) in mesh.faces.iter().zip(&mesh.triangles) {
        if face != top {
            continue;
        }
        let x = t.map(|j| mesh.points[j as usize].x + 0.26);
        assert!(!x.iter().any(|&u| u > 1e-8) || !x.iter().any(|&u| u < -1e-8));
    }
    for y in [-1., 1.] {
        let p = Vec3::new(-0.26, y, 1.);
        assert_eq!(
            mesh.points
                .iter()
                .filter(|q| p.distance(**q) < 1e-8)
                .count(),
            1
        );
    }
}

#[test]
fn crossing_ridges_share_one_position_and_four_normals() {
    use openkernel_geom::NurbsDirection;
    let mut b = openkernel_model::block(&Frame::world(), 2., 2., 1.).unwrap();
    let dir = |t| NurbsDirection {
        degree: 1,
        knots: KnotVector::from_distinct(&[0., t, 1.], &[2, 1, 2]).unwrap(),
        count: 3,
    };
    let mut points = Vec::new();
    let peak = Vec3::new(-0.26, 0.24, 1.4);
    for x in [-1., peak.x, 1.] {
        for y in [-1., peak.y, 1.] {
            points.push(if x == peak.x && y == peak.y {
                peak
            } else {
                Vec3::new(x, y, 1.)
            });
        }
    }
    let net = NurbsSurface::new(dir(0.37), dir(0.62), points, None).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let id = b.add_surface(Surface::Nurbs(net.clone()), Sense::Positive);
    b.set_face_surface(top, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.2)).unwrap();
    assert!(mesh.is_closed());
    assert_eq!(
        mesh.points
            .iter()
            .filter(|p| p.distance(peak) < 1e-8)
            .count(),
        1
    );
    let mut seen = [false; 4];
    let mut count = 0;
    for (i, t) in mesh.triangles.iter().enumerate() {
        if mesh.faces[i] != top {
            continue;
        }
        count += 1;
        let pts = t.map(|j| mesh.points[j as usize]);
        let c = (pts[0] + pts[1] + pts[2]) / 3.;
        let right = c.x > peak.x;
        let upper = c.y > peak.y;
        for (j, p) in pts.iter().enumerate() {
            assert!((p.x - peak.x) * (c.x - peak.x) >= -1e-10);
            assert!((p.y - peak.y) * (c.y - peak.y) >= -1e-10);
            if p.distance(peak) < 1e-8 {
                let n = net
                    .normal(
                        0.37 + if right { 1e-10 } else { -1e-10 },
                        0.62 + if upper { 1e-10 } else { -1e-10 },
                    )
                    .unwrap();
                assert!(mesh.normals[i][j].distance(n) < 1e-7);
                seen[usize::from(right) * 2 + usize::from(upper)] = true;
            }
            for q in [c, (*p + pts[(j + 1) % 3]) * 0.5] {
                let (u, v) = net.parameters_of(q);
                assert!(net.point(u, v).distance(q) <= 0.005);
            }
        }
    }
    assert!(seen.into_iter().all(|s| s));
    assert!(count < 1000, "{count}");
}

// A through opening clips both orthogonal ridge lines. The biquadratic
// height vanishes on all eight boundary segments, including the hole.
#[test]
fn two_crease_families_stop_at_a_hole() {
    use openkernel_geom::NurbsDirection;
    use openkernel_model::{block, subtract};
    let slab = block(&Frame::world(), 2., 2., 1.).unwrap();
    let tool = block(&Frame::at(-Vec3::Z), 0.8, 1., 3.).unwrap();
    let mut b = subtract(&slab, &tool).unwrap();
    let dir = NurbsDirection {
        degree: 2,
        knots: KnotVector::from_distinct(&[0., 0.5, 1.], &[3, 2, 3]).unwrap(),
        count: 5,
    };
    let mut pts = vec![];
    for (i, a) in [0., 0.3, -0.4, 0.3, 0.].into_iter().enumerate() {
        for (j, c) in [0., 0.25, -0.5, 0.25, 0.].into_iter().enumerate() {
            pts.push(Vec3::new(
                i as f64 * 0.5 - 1.,
                j as f64 * 0.5 - 1.,
                1. + a * c,
            ));
        }
    }
    let net = NurbsSurface::new(dir.clone(), dir, pts, None).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let id = b.add_surface(Surface::Nurbs(net.clone()), Sense::Positive);
    b.set_face_surface(top, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.2)).unwrap();
    assert!(mesh.is_closed());
    let mut count = 0;
    for (&f, t) in mesh.faces.iter().zip(&mesh.triangles) {
        if f != top {
            continue;
        }
        count += 1;
        let pts = t.map(|i| mesh.points[i as usize]);
        let c = (pts[0] + pts[1] + pts[2]) / 3.;
        assert!(c.x.abs() >= 0.4 - 1e-8 || c.y.abs() >= 0.5 - 1e-8);
        for (j, p) in pts.iter().enumerate() {
            assert!(p.x * c.x >= -1e-10 && p.y * c.y >= -1e-10, "{pts:?}");
            for q in [c, (*p + pts[(j + 1) % 3]) * 0.5] {
                let (u, v) = net.parameters_of(q);
                assert!(net.point(u, v).distance(q) <= 0.005);
            }
        }
    }
    assert!(count > 0 && count < 5000, "{count}");
    for p in [Vec3::X * 0.4, -Vec3::X * 0.4, Vec3::Y * 0.5, -Vec3::Y * 0.5] {
        assert_eq!(
            mesh.points
                .iter()
                .filter(|q| q.distance(p + Vec3::Z) < 1e-8)
                .count(),
            1
        );
    }
}

// Four longitudinal ridges, including a sharp periodic seam, cross
// the circumferential ridge of a square double frustum.
#[test]
fn creases_cross_a_periodic_seam() {
    for offset in [0, 1, 3] {
        square_drum(offset);
    }
}

fn square_drum(offset: usize) {
    use openkernel_geom::{Curve, NurbsDirection};
    let mut b = cylinder(&Frame::world(), 1., 2.).unwrap();
    let u = NurbsDirection {
        degree: 1,
        knots: KnotVector::from_distinct(&[0., 1., 2., 3., 4.], &[2, 1, 1, 1, 2]).unwrap(),
        count: 5,
    };
    let v = NurbsDirection {
        degree: 1,
        knots: KnotVector::from_distinct(&[0., 0.37, 1.], &[2, 1, 2]).unwrap(),
        count: 3,
    };
    let around = [Vec3::X, Vec3::Y, -Vec3::X, -Vec3::Y, Vec3::X];
    let points = around
        .into_iter()
        .flat_map(|p| [p, p * 1.25 + Vec3::Z * 0.8, p + Vec3::Z * 2.])
        .collect();
    let net = NurbsSurface::new(u, v, points, None)
        .unwrap()
        .with_periodic(true, false)
        .unwrap();
    let wall = b.faces().find(|&f| b.face(f).loops.len() == 2).unwrap();
    for e in b.edges().collect::<Vec<_>>() {
        let z = b.edge_curve(e).unwrap().0.point(0.).z;
        let section = net.iso_curve(true, z / 2.).unwrap();
        let poles = (0..=4)
            .map(|i| section.points()[(i + offset) % 4])
            .collect();
        let c = NurbsCurve::new(1, section.knots().clone(), poles, None)
            .unwrap()
            .with_periodic(true)
            .unwrap();
        let id = b.add_curve(Curve::Nurbs(c), Sense::Positive);
        b.set_edge_curve(e, Some(id));
    }
    let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(wall, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.2)).unwrap();
    assert!(mesh.is_closed());
    for p in &around[..4] {
        let q = *p * 1.25 + Vec3::Z * 0.8;
        assert_eq!(
            mesh.points.iter().filter(|x| x.distance(q) < 1e-8).count(),
            1
        );
    }
    for (i, t) in mesh.triangles.iter().enumerate() {
        if mesh.faces[i] != wall {
            continue;
        }
        let [a, b, c] = t.map(|i| mesh.points[i as usize]);
        let n = (b - a).cross(c - a).normalized().unwrap();
        for m in mesh.normals[i] {
            assert!(n.distance(m) < 1e-6, "{n:?} {m:?}");
        }
    }
    assert!(mesh.triangles.len() < 250, "{}", mesh.triangles.len());
}

// One side of the panel is flat. A through hole on that side
// touches the ridge at one vertex, follows it or grazes it inside an arc.
#[test]
fn holes_touch_or_follow_a_crease() {
    use openkernel_geom::NurbsDirection;
    use openkernel_model::{block, extrude, subtract, Profile};
    for shape in ["triangle", "rectangle", "circle"] {
        let flat = shape == "rectangle";
        let slab = block(&Frame::world(), 2., 2., 1.).unwrap();
        let mut points = vec![
            Vec3::new(0., 0., -1.),
            Vec3::new(0.6, -0.3, -1.),
            Vec3::new(0.6, 0.3, -1.),
        ];
        if flat {
            points[0].y = -0.3;
            points.push(Vec3::new(0., 0.3, -1.));
        }
        let tool = if shape == "circle" {
            cylinder(&Frame::at(Vec3::new(0.25, 0.13, -1.)), 0.25, 3.).unwrap()
        } else {
            extrude(&Profile::polygon(Vec3::Z, &points).unwrap(), Vec3::Z * 3.).unwrap()
        };
        let mut body = subtract(&slab, &tool).unwrap();
        let dir = NurbsDirection {
            degree: 2,
            knots: KnotVector::from_distinct(&[0., 0.5, 1.], &[3, 2, 3]).unwrap(),
            count: 5,
        };
        let mut poles = vec![];
        for i in 0..5 {
            for (j, h) in [0., 0.02, 0.16, 0.02, 0.].into_iter().enumerate() {
                poles.push(Vec3::new(
                    i as f64 * 0.5 - 1.,
                    j as f64 * 0.5 - 1.,
                    1. + if i == 1 { h } else { 0. },
                ));
            }
        }
        let top = body
            .faces()
            .find(|&f| body.face_normal(f, 0., 0.) == Some(Vec3::Z))
            .unwrap();
        let net = NurbsSurface::new(dir.clone(), dir, poles, None).unwrap();
        let id = body.add_surface(Surface::Nurbs(net), Sense::Positive);
        body.set_face_surface(top, Some(id), Sense::Positive);
        assert_eq!(check(&body), []);
        let mesh = tessellate(&body, &FacetOptions::new(0.006, 0.22)).unwrap();
        assert!(mesh.is_closed());
        if shape == "circle" {
            // The contact lies between consecutive edge samples.
            let touch = Vec3::new(0., 0.13, 1.);
            assert_eq!(
                mesh.points
                    .iter()
                    .filter(|p| p.distance(touch) < 1e-8)
                    .count(),
                1
            );
        }
        for (&f, t) in mesh.faces.iter().zip(&mesh.triangles) {
            if f != top {
                continue;
            }
            let pts = t.map(|j| mesh.points[j as usize]);
            let c = (pts[0] + pts[1] + pts[2]) / 3.;
            for p in pts {
                assert!(
                    p.x * c.x >= -1e-10 && p.y * c.y >= -1e-10,
                    "{shape} {pts:?}"
                );
            }
            if shape == "circle" {
                assert!((c.x - 0.25).hypot(c.y - 0.13) >= 0.25 - 0.006);
            } else {
                assert!(c.x < 0. || c.x > 0.6 || c.y.abs() >= if flat { 0.3 } else { 0.5 * c.x });
            }
        }
    }
}

// A perfectly straight side is a single chord in space. In the
// surface chart the same side crosses u=0 four times. The fold is
// active above v=1 and the lower half is a flat continuation.
#[test]
fn four_crease_hits_on_a_single_straight_chord() {
    repeated_crossings([0.1, 0.3, 0.55, 0.8], 0.04);
}

#[test]
fn four_crease_hits_between_two_adjacent_probes() {
    repeated_crossings([0.451, 0.465, 0.479, 0.493], 3.);
}

#[test]
fn two_grazing_crease_hits_inside_a_chord() {
    repeated_crossings([0.451, 0.451, 0.479, 0.479], 3.);
}

#[test]
fn crease_contacts_with_matching_curvature() {
    repeated_crossings([0.473; 4], 3.);
    repeated_crossings([0.451, 0.451, 0.451, 0.493], 3.);
}

fn repeated_crossings(roots: [f64; 4], scale: f64) {
    use openkernel_model::block;
    let mut b = block(&Frame::at(Vec3::new(0.5, 1., 0.)), 1., 2., 1.).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    let side = b
        .edges()
        .find(|&e| {
            b.edge_ends(e).unwrap().iter().all(|&v| {
                let p = b.position(v);
                p.x == 0. && p.z == 1.
            })
        })
        .unwrap();
    assert_eq!(b.edge_polyline(side, 0.003, 0.2).unwrap().points.len(), 2);

    let net = NurbsSurface::approximating(
        (
            2,
            KnotVector::from_distinct(&[-1., 0., 1.], &[3, 2, 3]).unwrap(),
        ),
        (
            4,
            KnotVector::from_distinct(&[0., 1., 2.], &[5, 4, 5]).unwrap(),
        ),
        (false, false),
        (false, false),
        1e-10,
        &mut |u, v| {
            let offset = scale
                * roots
                    .iter()
                    .map(|r| (if scale > 1. { v.min(1.) } else { v }) - r)
                    .product::<f64>();
            let z = 1. + u.max(0.) * (1. - u) * (v - 1.).max(0.) * (2. - v);
            Some((Vec3::new(u + (1. - u * u) * offset, v, z), 1.))
        },
    )
    .unwrap();
    let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(top, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.003, 0.2)).unwrap();
    assert!(mesh.is_closed());
    for y in roots {
        let q = Vec3::new(0., y, 1.);
        assert_eq!(
            mesh.points.iter().filter(|p| p.distance(q) < 1e-8).count(),
            1,
            "missing {y}"
        );
    }
}

// The left side of a circular hole crosses a curved u=0 isoline four
// times within a single chord. All four crossings lie in the flat
// portion of a face with a fold at the far end.
#[test]
fn clustered_crease_hits_on_a_round_hole() {
    round_hole(false);
}

#[test]
fn clustered_crease_hits_on_a_periodic_rational_trim() {
    round_hole(true);
}

fn round_hole(spline: bool) {
    use openkernel_geom::Curve;
    use openkernel_model::{block, subtract};
    let slab = block(&Frame::world(), 2., 2., 1.).unwrap();
    let tool = cylinder(&Frame::at(Vec3::new(0.4, 0., -1.)), 0.25, 3.).unwrap();
    let mut b = subtract(&slab, &tool).unwrap();
    let top = b
        .faces()
        .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
        .unwrap();
    if spline {
        let (edge, circle, sense) = b
            .edges()
            .find_map(|e| {
                let (Curve::Circle(c), sense) = b.edge_curve(e)? else {
                    return None;
                };
                (c.centre.z > 0.5).then_some((e, *c, sense))
            })
            .unwrap();
        let curve = b.add_curve(Curve::Nurbs(NurbsCurve::circle(&circle).unwrap()), sense);
        b.set_edge_curve(edge, Some(curve));
    }
    let hits = [0.004, 0.011, 0.018, 0.025];
    let left = |v: f64| 0.4 - (0.25_f64.powi(2) - v * v).sqrt();
    let net = NurbsSurface::approximating(
        (
            2,
            KnotVector::from_distinct(&[-1., 0., 1.], &[3, 2, 3]).unwrap(),
        ),
        (
            4,
            KnotVector::from_distinct(&[-1., 0., 0.03, 0.5, 1.], &[5, 4, 4, 4, 5]).unwrap(),
        ),
        (false, false),
        (false, false),
        1e-10,
        &mut |u, v| {
            let y = v.clamp(0., 0.03);
            // Interpolate the circle at the chosen ordinates, then
            // separate successive lobes by more than the model tolerance.
            let offset = hits
                .iter()
                .map(|&a| {
                    left(a)
                        * hits
                            .iter()
                            .filter(|&&b| b != a)
                            .map(|&b| (y - b) / (a - b))
                            .product::<f64>()
                })
                .sum::<f64>()
                + 3000. * hits.iter().map(|&a| y - a).product::<f64>();
            let z = 1. + u.max(0.) * (1. - u) * (v - 0.5).max(0.) * (1. - v);
            Some((Vec3::new(u + (1. - u * u) * offset, v, z), 1.))
        },
    )
    .unwrap();
    let id = b.add_surface(Surface::Nurbs(net), Sense::Positive);
    b.set_face_surface(top, Some(id), Sense::Positive);
    assert_eq!(check(&b), []);
    let mesh = tessellate(&b, &FacetOptions::new(0.005, 0.25)).unwrap();
    assert!(mesh.is_closed());
    for y in hits {
        let p = Vec3::new(left(y), y, 1.);
        assert_eq!(
            mesh.points
                .iter()
                .filter(|q| p.distance(**q) < 1e-8)
                .count(),
            1,
            "missing {p:?}"
        );
    }
}
