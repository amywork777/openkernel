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
