//! Original inch/foot inputs. Unit names are descriptive, the measure
//! and the referenced length unit give the actual conversion.
use openkernel_math::Frame;
use openkernel_model::{block, mass_properties};
use openkernel_step::{read_text, write_text, Schema};

fn converted() -> String {
    let mut part = block(&Frame::world(), 2., 4., 6.).unwrap();
    part.set_resolution(1000., 0.00001).unwrap();
    inches(&write_text(&part, Schema::Ap214).unwrap())
}

fn inches(file: &str) -> String {
    file.replace(
        "(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT($,.METRE.));",
        concat!(
            "(CONVERSION_BASED_UNIT('inch',#9001) LENGTH_UNIT() NAMED_UNIT(#9002));\n",
            "#9001=LENGTH_MEASURE_WITH_UNIT(LENGTH_MEASURE(25.4),#9003);\n",
            "#9002=DIMENSIONAL_EXPONENTS(1.,0.,0.,0.,0.,0.,0.);\n",
            "#9003=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));"
        ),
    )
}

fn verify(file: &str, unit: f64, uncertainty: f64) {
    let part = read_text(file).unwrap().remove(0);
    assert!((part.res_linear() - uncertainty).abs() < 1e-16);
    let m = mass_properties(&part).unwrap();
    assert!((m.volume - 48. * unit.powi(3)).abs() < 1e-10);
    let text = write_text(&part, Schema::Ap203).unwrap();
    let copy = read_text(&text).unwrap().remove(0);
    assert!((mass_properties(&copy).unwrap().volume - m.volume).abs() < 1e-10);
    assert_eq!(copy.res_linear(), part.res_linear());
}

#[test]
fn convert_geometry_and_uncertainty_by_their_own_units() {
    let file = converted();
    verify(&file, 0.0254, 2.54e-7);
    let accuracy = file
        .lines()
        .find(|l| l.contains("UNCERTAINTY_MEASURE_WITH_UNIT("))
        .unwrap();
    let (head, rest) = accuracy.split_once(",#").unwrap();
    let (_, tail) = rest.split_once(',').unwrap();
    verify(
        &file.replace(accuracy, &format!("{head},#9003,{tail}")),
        0.0254,
        1e-8,
    );
    let feet = file.replace("'inch',#9001", "'foot',#9005").replace(
        "#9001=",
        concat!(
            "#9004=(CONVERSION_BASED_UNIT('inch',#9001) LENGTH_UNIT() NAMED_UNIT(#9002));\n",
            "#9005=MEASURE_WITH_UNIT(POSITIVE_LENGTH_MEASURE(12.),#9004);\n#9001="
        ),
    );
    verify(&feet, 0.3048, 3.048e-6);
    let (left, rest) = feet.split_once("GLOBAL_UNIT_ASSIGNED_CONTEXT((").unwrap();
    let (_, right) = rest.split_once("))").unwrap();
    verify(&format!("{left}{right}"), 0.3048, 3.048e-6);
}

#[test]
fn reject_cycles_wrong_dimensions_and_conflicting_assignments() {
    let file = converted();
    for (a, b) in [
        ("25.4", "0."),
        ("25.4", "-1."),
        ("LENGTH_MEASURE(25.", "PLANE_ANGLE_MEASURE(25."),
        ("1.,0.,0.,0.,0.,0.,0.", "2.,0.,0.,0.,0.,0.,0."),
        ("#9003);", "#9002);"),
        ("#9003);", "#99999);"),
        (
            "GLOBAL_UNIT_ASSIGNED_CONTEXT((",
            "GLOBAL_UNIT_ASSIGNED_CONTEXT((#9003,",
        ),
        (
            "#9003);",
            "#9004);\n#9004=(CONVERSION_BASED_UNIT('loop',#9001) LENGTH_UNIT() NAMED_UNIT(#9002));",
        ),
    ] {
        let bad = file.replace(a, b);
        assert_ne!(file, bad);
        assert!(read_text(&bad).is_err(), "{a} => {b}");
    }
}

#[test]
fn converted_assembly_scales_translations_and_shapes_once() {
    use openkernel_math::{Transform, Vec3};
    use openkernel_step::{read_assembly, write_assembly, Assembly, Instance};

    let rotation = Transform::rotation(Vec3::ZERO, Vec3::X, 1.).unwrap();
    let offset = Vec3::new(4., 7., -6.);
    let assembly = Assembly {
        parts: vec![block(&Frame::world(), 1., 2., 3.).unwrap()],
        instances: vec![Instance {
            part: 0,
            transform: rotation.then(&Transform::translation(offset)),
        }],
    };
    let text = write_assembly(&assembly, Schema::Ap214).unwrap();
    let copy = read_assembly(&inches(&text)).unwrap();
    let t = copy.instances[0].transform;
    let inch: f64 = 0.0254;
    assert!(t.offset().distance(offset * inch) < 1e-14);
    for p in [Vec3::X, Vec3::Y, Vec3::Z] {
        assert!(t.point(p).distance(rotation.point(p) + offset * inch) < 1e-14);
    }
    let v = mass_properties(&copy.parts[0]).unwrap().volume;
    assert!((v - 6. * inch.powi(3)).abs() < 1e-14);
}

fn degrees(text: &str) -> String {
    let source = "(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));";
    assert!(text.contains(source));
    text.replace(
        source,
        concat!(
        "(CONVERSION_BASED_UNIT('degree',#9100) NAMED_UNIT(#9101) PLANE_ANGLE_UNIT());\n",
        "#9100=PLANE_ANGLE_MEASURE_WITH_UNIT(PLANE_ANGLE_MEASURE(0.017453292519943295),#9102);\n",
        "#9101=DIMENSIONAL_EXPONENTS(0.,0.,0.,0.,0.,0.,0.);\n",
        "#9102=(NAMED_UNIT(*) PLANE_ANGLE_UNIT() SI_UNIT($,.RADIAN.));"
    ),
    )
}

#[test]
fn plane_angle_context_converts_semi_angles_but_not_radii() {
    let b = openkernel_model::cone(&Frame::world(), 5., 1., 4.).unwrap();
    let input = write_text(&b, Schema::Ap214).unwrap();
    let cone = input
        .lines()
        .find(|s| s.contains("=CONICAL_SURFACE("))
        .unwrap();
    let (head, _) = cone.rsplit_once(',').unwrap();
    let file = degrees(&input).replace(cone, &format!("{head},45.);"));
    let expected = mass_properties(&b).unwrap();
    let shape = read_text(&file).unwrap().remove(0);
    let props = mass_properties(&shape).unwrap();
    assert!((props.volume - expected.volume).abs() < 1e-9);
    assert!((props.area - expected.area).abs() < 1e-9);
    let inches = read_text(&inches(&file)).unwrap().remove(0);
    assert!(
        (mass_properties(&inches).unwrap().volume - expected.volume * 0.0254_f64.powi(3)).abs()
            < 1e-12
    );
    for (from, to) in [
        ("PLANE_ANGLE_MEASURE(", "LENGTH_MEASURE("),
        ("0.,0.,0.,0.,0.,0.,0.", "1.,0.,0.,0.,0.,0.,0."),
        ("0.017453292519943295", "-0.017453292519943295"),
        (
            "GLOBAL_UNIT_ASSIGNED_CONTEXT((",
            "GLOBAL_UNIT_ASSIGNED_CONTEXT((#9102,",
        ),
        ("#9102);", "#9100);"),
    ] {
        let malformed = file.replace(from, to);
        assert_ne!(malformed, file);
        assert!(read_text(&malformed).is_err(), "{from} => {to}");
    }
}

#[test]
fn degree_chart_with_mm_height_and_trimmed_arc() {
    let quarter = include_str!("corpus/quarter-cylinder.stp");
    let chart = degrees(quarter).replace("1.5707963267948966", "90.");
    let input = chart.replace(
        "#31=SURFACE_CURVE('',#41,(#51),.PCURVE_S1.);",
        "#31=TRIMMED_CURVE('',#41,(PARAMETER_VALUE(0.)),(PARAMETER_VALUE(90.)),.T.,.PARAMETER.);",
    );
    let original = read_text(quarter).unwrap().remove(0);
    for text in [chart, input] {
        let part = read_text(&text).unwrap().remove(0);
        for (a, b) in original.edges().zip(part.edges()) {
            for n in 0..=16 {
                let sample = |body: &openkernel_topo::Body, e| {
                    let t = body.edge_interval(e).unwrap().at(n as f64 / 16.);
                    body.edge_curve(e).unwrap().0.point(t)
                };
                assert!(sample(&original, a).distance(sample(&part, b)) < 1e-12);
            }
        }
    }
}

#[test]
fn angle_scaling_on_rational_chart_controls_leaves_knots_alone() {
    let metric=include_str!("corpus/quarter-cylinder.stp")
        .replace("#15,#16,#31","#15,#16,#51")
        .replace("#61=LINE('',#71,#81);",concat!(
            "#61=(BOUNDED_CURVE() B_SPLINE_CURVE(2,(#71,#75,#72),.UNSPECIFIED.,.F.,.F.) ",
            "B_SPLINE_CURVE_WITH_KNOTS((3,3),(0.,1.),.UNSPECIFIED.) CURVE() GEOMETRIC_REPRESENTATION_ITEM() ",
            "RATIONAL_B_SPLINE_CURVE((1.,.75,1.)) REPRESENTATION_ITEM(''));\n",
            "#75=CARTESIAN_POINT('',(.7853981633974483,4.));"));
    let converted = degrees(&metric)
        .replace("1.5707963267948966", "90.")
        .replace(".7853981633974483", "45.");
    let a = read_text(&metric).unwrap().remove(0);
    let b = read_text(&converted).unwrap().remove(0);
    openkernel_topo::compare(&a, &b).unwrap();
}

#[test]
fn angular_spline_charts_on_curved_supports() {
    use openkernel_geom::Curve;
    use openkernel_math::Vec3;
    let template = degrees(include_str!("corpus/quarter-cylinder.stp"));
    for (kind, support) in [
        "SPHERICAL_SURFACE('',#7,2.)",
        "TOROIDAL_SURFACE('',#7,3.,2.)",
        "CONICAL_SURFACE('',#7,2.,45.)",
    ]
    .into_iter()
    .enumerate()
    {
        let high = if kind == 2 { 2. } else { 30. };
        let uv = [(0., 0.), (90., 0.), (90., high), (0., high)];
        let point = |u: f64, v: f64| {
            let (s, c) = u.to_radians().sin_cos();
            let (h, r) = if kind == 2 {
                (v, 2. + v)
            } else {
                let (sin, cos) = v.to_radians().sin_cos();
                (2. * sin, 2. * cos + if kind == 1 { 3. } else { 0. })
            };
            Vec3::new(10. + h, 20. + r * c, 30. + r * s)
        };
        let mut file = template.replace("CYLINDRICAL_SURFACE('',#7,2.)", support);
        let replace = |file: &mut String, id: usize, def: String| {
            let prefix = format!("#{id}=");
            let old = file.lines().find(|line| line.starts_with(&prefix)).unwrap();
            *file = file.replace(old, &format!("{prefix}{def};"));
        };
        for (i, &(u, v)) in uv.iter().enumerate() {
            let q = point(u, v);
            replace(
                &mut file,
                11 + i,
                format!("CARTESIAN_POINT('',({:?},{:?},{:?}))", q.x, q.y, q.z),
            );
            replace(
                &mut file,
                71 + i,
                format!("CARTESIAN_POINT('',({u:?},{v:?}))"),
            );
            replace(
                &mut file,
                61 + i,
                format!(
                    "BEZIER_CURVE('',1,(#{},#{}),.UNSPECIFIED.,.F.,.F.)",
                    71 + i,
                    71 + (i + 1) % 4
                ),
            );
            replace(
                &mut file,
                25 + i,
                format!(
                    "EDGE_CURVE('',#{},#{},#{},.T.)",
                    15 + i,
                    15 + (i + 1) % 4,
                    51 + i
                ),
            );
        }
        let b = read_text(&file).unwrap().remove(0);
        let xt = openkernel_xt::write_text(&[&b], &Default::default()).unwrap();
        let copy = openkernel_xt::read_text(&xt).unwrap().remove(0);
        openkernel_topo::compare(&b, &copy).unwrap();
        let output = write_text(&copy, Schema::Ap214).unwrap();
        let part = read_text(&output).unwrap().remove(0);
        for b in [&b, &part] {
            assert_eq!(b.edges().count(), 4);
            for (i, e) in b.edges().enumerate() {
                let (Curve::Sp(sp), _) = b.edge_curve(e).unwrap() else {
                    panic!()
                };
                let (u, v) = uv[i];
                let (u1, v1) = uv[(i + 1) % 4];
                for j in 0..=16 {
                    let t = j as f64 / 16.;
                    let expected = point(u + t * (u1 - u), v + t * (v1 - v)) * 0.001;
                    assert!(
                        sp.point(t).distance(expected) < 1e-10,
                        "{kind} {i} {t} {expected:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn derived_conversion_dimensions_follow_the_base_unit() {
    let text = converted().replace("NAMED_UNIT(#9002)", "NAMED_UNIT(*)");
    verify(&text, 0.0254, 2.54e-7);
    // A derived length dimension cannot turn an angular base into length.
    let bad = text.replace(
        "LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.)",
        "PLANE_ANGLE_UNIT() NAMED_UNIT(*) SI_UNIT($,.RADIAN.)",
    );
    assert!(read_text(&bad).is_err());
}

#[test]
fn auxiliary_context_does_not_change_brep_units_or_uncertainty() {
    let text = write_text(&block(&Frame::world(), 2., 4., 6.).unwrap(), Schema::Ap214).unwrap();
    let augmented = text.replace(
        "ENDSEC;\nEND-ISO",
        concat!(
            "#9001=(LENGTH_UNIT() NAMED_UNIT(*) SI_UNIT(.MILLI.,.METRE.));\n",
            "#9002=UNCERTAINTY_MEASURE_WITH_UNIT(LENGTH_MEASURE(0.01),#9001,'','');\n",
            "#9003=(GEOMETRIC_REPRESENTATION_CONTEXT(3) GLOBAL_UNIT_ASSIGNED_CONTEXT((#9001)) ",
            "GLOBAL_UNCERTAINTY_ASSIGNED_CONTEXT((#9002)) REPRESENTATION_CONTEXT('',''));\n",
            "#9004=SHAPE_REPRESENTATION('',(),#9003);\nENDSEC;\nEND-ISO"
        ),
    );
    assert_ne!(augmented, text);
    let original = read_text(&text).unwrap().remove(0);
    let actual = read_text(&augmented).unwrap().remove(0);
    assert_eq!(actual.res_linear(), original.res_linear());
    assert_eq!(mass_properties(&actual).unwrap().volume, 48.);
}
