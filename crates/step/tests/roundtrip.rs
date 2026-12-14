use openkernel_math::Frame;
use openkernel_model::{block, cylinder, sphere};
use openkernel_step::{part21, write_text, Schema};

#[test]
fn closed_shells() {
    let frame = Frame::world();
    for b in [
        sphere(&frame, 2.).unwrap(),
        cylinder(&frame, 2., 3.).unwrap(),
        block(&frame, 2., 3., 4.).unwrap(),
    ] {
        for schema in [Schema::Ap203, Schema::Ap214] {
            let text = write_text(&b, schema).unwrap();
            let document = part21::parse(&text).unwrap();
            let count = |name: &str| {
                document
                    .data
                    .values()
                    .flatten()
                    .filter(|r| r.name == name)
                    .count()
            };
            assert_eq!(count("ADVANCED_FACE"), b.census().faces);
            assert_eq!(count("EDGE_CURVE"), b.census().edges);
            assert_eq!(count("ORIENTED_EDGE"), b.census().fins);
            assert_eq!(count("MANIFOLD_SOLID_BREP"), 1);
        }
    }
}

#[test]
fn restored_geometry_and_topology() {
    use openkernel_math::Vec3;
    use openkernel_step::read_text;
    let f = Frame::from_z(Vec3::new(3., 2., 1.), Vec3::new(0., 1., 1.)).unwrap();
    let frustum = openkernel_xt::read_text(include_str!("../../../xt/tests/corpus/frustum.x_t"))
        .unwrap()
        .remove(0);
    let torus = openkernel_xt::read_text(include_str!("../../../xt/tests/corpus/torus.x_t"))
        .unwrap()
        .remove(0);
    for b in [
        block(&f, 1., 2., 3.).unwrap(),
        sphere(&f, 1.5).unwrap(),
        cylinder(&f, 3., 2.).unwrap(),
        frustum,
        torus,
    ] {
        for schema in [Schema::Ap203, Schema::Ap214] {
            let file = write_text(&b, schema).unwrap();
            let restored = read_text(&file).unwrap();
            assert_eq!(restored.len(), 1);
            let copy = &restored[0];
            assert_eq!(copy.census(), b.census());
            for (a, z) in b.faces().zip(copy.faces()) {
                let n = b.face_normal(a, 0.5, 0.1).unwrap();
                assert!(n.distance(copy.face_normal(z, 0.5, 0.1).unwrap()) < 1e-10);
            }
            for a in b.vertices() {
                assert!(copy
                    .vertices()
                    .any(|v| copy.position(v).distance(b.position(a)) < 1e-10));
            }
            assert!(openkernel_xt::write_text(&[copy], &Default::default()).is_ok());
        }
    }
}

#[test]
fn units_and_broken_references() {
    use openkernel_step::read_text;
    let b = block(&Frame::world(), 2., 4., 6.).unwrap();
    let file = write_text(&b, Schema::Ap214)
        .unwrap()
        .replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)");
    let scaled = read_text(&file).unwrap();
    assert!(scaled[0]
        .vertices()
        .all(|v| (scaled[0].position(v).x.abs() - 0.001).abs() < 1e-12));
    assert!(read_text(&file.replace("CLOSED_SHELL", "OPEN_SHELL")).is_err());
    assert!(read_text(&file.replace("VERTEX_POINT('',#", "VERTEX_POINT('',#999")).is_err());
    assert!(read_text(&file.replace(".MILLI.", ".UNKNOWN.")).is_err());
}

#[test]
fn rectangular_spline_grid_and_weighted_curve() {
    use openkernel_geom::{Curve, KnotVector, NurbsCurve, NurbsDirection, NurbsSurface, Surface};
    use openkernel_math::Vec3;
    use openkernel_topo::Sense;
    for rational in [true, false] {
        let mut b = block(&Frame::world(), 2., 4., 6.).unwrap();
        let f = b
            .faces()
            .find(|&f| b.face_normal(f, 0., 0.) == Some(Vec3::Z))
            .unwrap();
        let net = [-1., 0., 1.]
            .into_iter()
            .flat_map(|x| [-2., 2.].map(|y| Vec3::new(x, y, 6.)))
            .collect();
        let axis = |degree| NurbsDirection {
            degree,
            knots: KnotVector::bezier(degree, 0., 1.).unwrap(),
            count: degree + 1,
        };
        let surface = NurbsSurface::new(
            axis(2),
            axis(1),
            net,
            rational.then(|| vec![1., 1., 2., 2., 1., 1.]),
        )
        .unwrap();
        let expected = surface.point(0.3, 0.6);
        let s = b.add_surface(Surface::Nurbs(surface), Sense::Positive);
        b.set_face_surface(f, Some(s), Sense::Positive);
        let e = b.edges().next().unwrap();
        let [a, z] = b.edge_ends(e).unwrap().map(|v| b.position(v));
        let c = NurbsCurve::new(
            2,
            KnotVector::bezier(2, 0., 1.).unwrap(),
            vec![a, a.lerp(z, 0.5), z],
            rational.then(|| vec![1., 2., 1.]),
        )
        .unwrap();
        let q = c.point(0.25);
        let curve = b.add_curve(Curve::Nurbs(c), Sense::Positive);
        b.set_edge_curve(e, Some(curve));
        let text = write_text(&b, Schema::Ap214).unwrap();
        let restored = openkernel_step::read_text(&text).unwrap();
        let body = &restored[0];
        let patch = body
            .surfaces()
            .find_map(|s| match body.surface(s).def.as_basic()? {
                Surface::Nurbs(g) => Some(g),
                _ => None,
            })
            .unwrap();
        assert_eq!(patch.counts(), (3, 2));
        assert!(patch.point(0.3, 0.6).distance(expected) < 1e-12);
        let c = body
            .curves()
            .find_map(|id| match body.curve(id).def.as_basic()? {
                Curve::Nurbs(g) => Some(g),
                _ => None,
            })
            .unwrap();
        assert_eq!(c.is_rational(), rational);
        assert!(c.point(0.25).distance(q) < 1e-12);
    }
}

#[test]
fn independent_metric_sphere() {
    use openkernel_math::Vec3;
    let input = include_str!("corpus/metric-sphere.stp");
    let b = &openkernel_step::read_text(input).unwrap()[0];
    let id = b.surfaces().next().unwrap();
    let Some(openkernel_geom::Surface::Sphere(s)) = b.surface(id).def.as_basic() else {
        panic!("sphere expected")
    };
    assert_eq!(s.radius, 0.025);
    assert!(s.centre.distance(Vec3::new(0.1, -0.2, 0.3)) < 1e-14);
    assert_eq!(s.axis, Vec3::Z);
    assert_eq!(b.census().loops, 0);
}

#[test]
fn cavity_keeps_an_inward_normal_across_both_formats() {
    use openkernel_geom::{Sphere, Surface};
    use openkernel_math::Vec3;
    use openkernel_topo::Sense;
    let mut b = sphere(&Frame::world(), 3.).unwrap();
    let solid = b.regions().find(|&r| b.region(r).solid).unwrap();
    let hole = b.add_region(false);
    let cavity = b.add_shell(hole);
    let wall = b.add_shell(solid);
    let s = b.add_surface(
        Surface::Sphere(Sphere::new(Vec3::ZERO, 1., Vec3::Z, Vec3::X).unwrap()),
        Sense::Positive,
    );
    b.add_face(Some(s), Sense::Negative, cavity, wall);
    let file = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let xt = &openkernel_xt::read_text(&file).unwrap()[0];
    openkernel_topo::compare(&b, xt).unwrap();
    let text = write_text(xt, Schema::Ap214).unwrap();
    assert!(text.contains("BREP_WITH_VOIDS"));
    let step = &openkernel_step::read_text(&text).unwrap()[0];
    assert_eq!(step.census(), b.census());
    for face in step.faces() {
        let exterior = step.shell(step.face(face).front_shell).region == step.exterior();
        let expected = if exterior { Vec3::X } else { -Vec3::X };
        assert_eq!(step.face_normal(face, 0., 0.).unwrap(), expected);
    }
}

#[test]
fn open_sheet_through_step_and_xt() {
    use openkernel_step::read_text;
    use openkernel_topo::{BodyKind, Sense};
    let file = include_str!("corpus/disc.stp");
    let b = read_text(file).unwrap().remove(0);
    assert_eq!(b.kind(), BodyKind::Sheet);
    assert_eq!(b.census().edges, 1);
    assert_eq!(b.census().vertices, 0);
    assert_eq!(b.fin(b.fins().next().unwrap()).sense, Sense::Positive);
    let x = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
    let copy = openkernel_xt::read_text(&x).unwrap().remove(0);
    for schema in [Schema::Ap203, Schema::Ap214] {
        let out = write_text(&copy, schema).unwrap();
        assert!(out.contains("OPEN_SHELL("));
        assert!(!out.contains("MANIFOLD_SOLID_BREP("));
        let restored = read_text(&out).unwrap().remove(0);
        assert_eq!(restored.kind(), BodyKind::Sheet);
        assert_eq!(restored.census(), b.census());
    }
    for bad in [
        file.replace("OPEN_SHELL", "CLOSED_SHELL"),
        file.replace("(#5)", "()"),
        file.replace("(#5)", "(#5,#5)"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn cone_axis_and_resolution_on_both_sides_of_apex() {
    use openkernel_geom::Surface;
    use openkernel_math::Vec3;
    use openkernel_model::cone;
    use openkernel_step::read_text;
    let frame = Frame::from_z(Vec3::new(1., 3., -1.), Vec3::new(2., 3., 5.)).unwrap();
    for (base, top) in [(3., 0.), (0., 3.), (2., 3.), (3., 1.)] {
        let mut b = cone(&frame, base, top, 4.).unwrap();
        b.set_resolution(b.res_size(), 7e-7).unwrap();
        let text = write_text(&b, Schema::Ap214).unwrap();
        let copy = read_text(&text).unwrap().remove(0);
        assert_eq!(copy.census(), b.census());
        let face = copy
            .faces()
            .find(|&f| {
                matches!(
                    copy.surface(copy.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Cone(_))
                )
            })
            .unwrap();
        let normal = copy.face_normal(face, 0., 0.).unwrap();
        let expected = (frame.x() * 4. + frame.z() * (base - top))
            .normalized()
            .unwrap();
        assert!(normal.distance(expected) < 1e-10);
        assert_eq!(copy.res_linear(), b.res_linear());
        let xt = openkernel_xt::write_text(&[&copy], &Default::default()).unwrap();
        openkernel_topo::compare(&copy, &openkernel_xt::read_text(&xt).unwrap()[0]).unwrap();
        let milli = text.replace("SI_UNIT($,.METRE.)", "SI_UNIT(.MILLI.,.METRE.)");
        assert!((read_text(&milli).unwrap()[0].res_linear() - 7e-10).abs() < 1e-20);
        for bad in [
            text.replace(".RADIAN.", ".DEGREE."),
            text.replace("LENGTH_MEASURE(7.0E-7)", "LENGTH_MEASURE(-1.)"),
            text.replace("LENGTH_MEASURE(", "PLANE_ANGLE_MEASURE("),
        ] {
            assert_ne!(text, bad);
            assert!(read_text(&bad).is_err());
        }
    }
}

#[test]
fn explicit_space_curve_master_and_missing_associations() {
    use openkernel_step::read_text;
    let disc = include_str!("corpus/disc.stp")
        .replace("#12,#12,#13", "#12,#12,#30")
        .replace("#100=", "#30=SURFACE_CURVE('',#13,(#8),.CURVE_3D.);\n#100=");
    let body = read_text(&disc).unwrap().remove(0);
    assert_eq!(body.census().edges, 1);
    for bad in [
        disc.replace("#13,(#8)", "#30,(#8)"),
        disc.replace("(#8)", "(#800)"),
        disc.replace("(#8)", "(#12)"),
        disc.replace("CURVE_3D", "PCURVE_S1"),
        disc.replace("SURFACE_CURVE", "SEAM_CURVE"),
        disc.replace("SURFACE_CURVE", "INTERSECTION_CURVE"),
    ] {
        assert!(read_text(&bad).is_err());
    }
}

#[test]
fn euler_splits_retain_shared_curves_and_surfaces() {
    use openkernel_geom::Line;
    use openkernel_topo::Sense;
    let mut b = block(&Frame::world(), 2., 3., 4.).unwrap();
    let f = b.faces().next().unwrap();
    let ring = b.loop_(b.face(f).loops[0]).fins();
    let (u, v) = (ring[0], ring[2]);
    let line = Line::through(
        b.position(b.fin_vertex(u).unwrap()),
        b.position(b.fin_vertex(v).unwrap()),
    )
    .unwrap();
    let (diagonal, _) = b.make_edge_face(u, v).unwrap();
    let c = b.add_curve(line, Sense::Positive);
    b.set_edge_curve(diagonal, Some(c));
    let [a, z] = b.edge_ends(diagonal).unwrap().map(|v| b.position(v));
    b.split_edge(diagonal, a.lerp(z, 0.25));
    let text = write_text(&b, Schema::Ap214).unwrap();
    assert_eq!(text.matches("=PLANE(").count(), 6);
    assert_eq!(text.matches("=LINE(").count(), 13);
    let copy = openkernel_step::read_text(&text).unwrap().remove(0);
    assert_eq!(copy.census(), b.census());
    assert!(copy.curves().any(|c| copy
        .edges()
        .filter(|&e| copy.edge(e).curve == Some(c))
        .count()
        == 2));
    assert!(copy.surfaces().any(|s| copy
        .faces()
        .filter(|&f| copy.face(f).surface == Some(s))
        .count()
        == 2));
}

#[test]
fn intersecting_planes_share_their_step_surface_ids() {
    use openkernel_geom::IntersectionCurve;
    use openkernel_topo::Sense;
    let mut b = block(&Frame::world(), 2., 3., 4.).unwrap();
    let original = b.census();
    let edges = b.edges().collect::<Vec<_>>();
    for e in edges {
        let points = b.edge_ends(e).unwrap().map(|v| b.position(v));
        let support = |i: usize| {
            let face = b.fin_face(b.edge(e).fins[i]);
            b.surface(b.face(face).surface.unwrap())
                .def
                .as_basic()
                .unwrap()
                .clone()
        };
        let branch =
            IntersectionCurve::new(support(0), support(1), points.to_vec(), false).unwrap();
        let sense = if branch.chart()[0].point == points[0] {
            Sense::Positive
        } else {
            Sense::Negative
        };
        let c = b.add_curve(branch, sense);
        b.set_edge_curve(e, Some(c));
    }
    let file = write_text(&b, Schema::Ap214).unwrap();
    assert_eq!(file.matches("=PLANE(").count(), 6);
    assert_eq!(file.matches("=INTERSECTION_CURVE(").count(), 12);
    let copy = openkernel_step::read_text(&file).unwrap().remove(0);
    assert_eq!(copy.census(), original);
    for e in copy.edges() {
        let ends = copy.edge_ends(e).unwrap().map(|v| copy.position(v));
        let (curve, sense) = copy.edge_curve(e).unwrap();
        let openkernel_geom::Curve::Line(line) = curve else {
            panic!("expected analytic line")
        };
        assert!((ends[1] - ends[0]).dot(line.direction) * sense.sign() > 0.);
        assert!(b
            .edges()
            .any(|id| b.edge_ends(id).unwrap().map(|v| b.position(v)) == ends));
    }
    assert!(openkernel_topo::check(&copy).is_empty());
}

#[test]
fn island_in_a_void_is_a_separate_step_solid() {
    use openkernel_geom::{Sphere, Surface};
    use openkernel_math::Vec3;
    use openkernel_topo::Sense;
    let mut b = sphere(&Frame::world(), 3.).unwrap();
    let solid = b.regions().find(|&r| b.region(r).solid).unwrap();
    let hole = b.add_region(false);
    let island = b.add_region(true);
    for (back, radius, sense) in [(solid, 2., Sense::Negative), (island, 1., Sense::Positive)] {
        let front = b.add_shell(hole);
        let back = b.add_shell(back);
        let s = b.add_surface(
            Surface::Sphere(Sphere::new(Vec3::ZERO, radius, Vec3::Z, Vec3::X).unwrap()),
            Sense::Positive,
        );
        b.add_face(Some(s), sense, front, back);
    }
    let text = write_text(&b, Schema::Ap214).unwrap();
    assert_eq!(text.matches("=BREP_WITH_VOIDS(").count(), 1);
    assert_eq!(text.matches("=MANIFOLD_SOLID_BREP(").count(), 1);
    let parts = openkernel_step::read_text(&text).unwrap();
    assert_eq!(parts.len(), 2);
    for (part, scale) in parts.iter().zip([19., 1.]) {
        let props = openkernel_model::mass_properties(part).unwrap();
        assert!((props.volume - 4. * std::f64::consts::PI * scale / 3.).abs() < 1e-8);
    }
}

#[test]
fn references_can_straddle_holes_and_the_largest_part21_label() {
    let reference = include_str!("corpus/metric-sphere.stp");
    let base = openkernel_step::read_text(reference).unwrap().remove(0);
    // #4 is the centre. Removing a low label leaves a hole in the
    // fast lookup, and every use must go through the sparse map.
    let high = reference
        .replace("#4,", "#4294967295,")
        .replace("#4=", "#4294967295=");
    let copy = openkernel_step::read_text(&high).unwrap().remove(0);
    openkernel_topo::compare(&base, &copy).unwrap();
    for invalid in [
        high.replace("#4294967295,", "#4,"),
        high.replace("#4294967295,", "#4294967294,"),
    ] {
        assert!(openkernel_step::read_text(&invalid).is_err());
    }
}
