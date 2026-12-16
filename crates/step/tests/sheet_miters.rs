mod sheet_checks;
use sheet_checks::exchange;
use openkernel_model::*;
use openkernel_geom::Surface;
use openkernel_math::Frame;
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
