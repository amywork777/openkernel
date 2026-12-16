mod sheet_checks;
use openkernel_geom::Surface;
use openkernel_math::Frame;
use openkernel_model::*;
use sheet_checks::exchange;
#[test]
fn three_plane_miters_and_round_cap_joins() {
    let cube = block(&Frame::world(), 1., 1., 1.).unwrap();
    let corner = cube
        .vertices()
        .min_by(|&a, &b| cube.position(a).norm().total_cmp(&cube.position(b).norm()))
        .unwrap();
    let mut faces = Vec::new();
    for e in cube.edges_at(corner) {
        for f in cube.faces_of_edge(e) {
            if !faces.contains(&f) {
                faces.push(f);
            }
        }
    }
    let sheet = extract_sheet(&cube, &faces).unwrap();
    for d in [-0.1_f64, 0.1] {
        let solid = thicken_sheet(&sheet, d).unwrap();
        assert!(
            (mass_properties(&solid).unwrap().volume - ((1. + d).powi(3) - 1.).abs()).abs() < 1e-8
        );
        exchange(&solid);
    }
    let cyl = cylinder(&Frame::world(), 2., 3.).unwrap();
    let faces:Vec<_>=cyl.faces().filter(|&f| !matches!(cyl.surface(cyl.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p)) if p.point.z.abs()<1e-8)).collect();
    let sheet = extract_sheet(&cyl, &faces).unwrap();
    for d in [-0.1_f64, 0.1] {
        let solid = thicken_sheet(&sheet, d).unwrap();
        let expected = std::f64::consts::PI * ((2. + d).powi(2) * (3. + d) - 12.).abs();
        assert!((mass_properties(&solid).unwrap().volume - expected).abs() < 1e-7);
        exchange(&solid);
    }
}

#[test]
fn tolerant_miter_caps_preserve_curves_and_budgets() {
    let cube = block(&Frame::world(), 1., 1., 1.).unwrap();
    let faces = cube.faces_of_edge(cube.edges().next().unwrap());
    let skin = extract_sheet(&cube, &faces).unwrap();
    let skin = tolerant_sheet(&skin, 1e-6).unwrap();
    let solid = thicken_sheet(&skin, 0.1).unwrap();
    assert!(solid.edges().any(|e| solid.edge(e).tolerance == Some(1e-6)));
    exchange(&solid);
    let cyl = cylinder(&Frame::world(), 2., 3.).unwrap();
    let faces:Vec<_>=cyl.faces().filter(|&f| !matches!(cyl.surface(cyl.face(f).surface.unwrap()).def.as_basic(),Some(Surface::Plane(p)) if p.point.z.abs()<1e-8)).collect();
    let skin = tolerant_sheet(&extract_sheet(&cyl, &faces).unwrap(), 1e-6).unwrap();
    for d in [-0.1, 0.1] {
        exchange(&thicken_sheet(&skin, d).unwrap());
    }
}

#[test]
fn tolerant_miter_retains_a_real_gap_on_the_original_cap() {
    use openkernel_math::Transform;
    let cube = block(&Frame::world(), 1., 1., 1.).unwrap();
    let faces = cube.faces_of_edge(cube.edges().next().unwrap());
    let a = tolerant_sheet(&extract_sheet(&cube, &[faces[0]]).unwrap(), 1e-6).unwrap();
    let b = extract_sheet(&cube, &[faces[1]]).unwrap();
    let n = b.face_normal(b.faces().next().unwrap(), 0., 0.).unwrap();
    let b = copy_under(&b, &Transform::translation(n * 2e-7));
    let skin = sew_sheets(&[&a, &b]).unwrap();
    for d in [-0.1, 0.1] {
        let solid = thicken_sheet(&skin, d).unwrap();
        assert!(solid.edges().any(|e| solid.edge(e).tolerance == Some(1e-6)));
        exchange(&solid);
    }
}

