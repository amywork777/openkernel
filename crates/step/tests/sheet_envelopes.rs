use openkernel_geom::Surface;
use openkernel_math::{Frame, Vec3};
use openkernel_model::*;
use openkernel_step::{read_text, write_text, Schema};
use openkernel_topo::BodyKind;

fn exchange(body: &Body) {
    let step = write_text(body, Schema::Ap242).unwrap();
    let xt = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    let a = mass_properties(body).unwrap();
    for restored in [
        read_text(&step).unwrap().remove(0),
        openkernel_xt::read_text(&xt).unwrap().remove(0),
    ] {
        assert_eq!(restored.kind(), body.kind());
        assert!(openkernel_topo::check(&restored).is_empty());
        let b = mass_properties(&restored).unwrap();
        assert!((a.volume - b.volume).abs() < 1e-8 * a.volume.max(1.));
        assert!((a.area - b.area).abs() < 1e-8 * a.area.max(1.));
        if body.kind() == BodyKind::Sheet {
            assert_eq!(b.volume, 0.);
            assert!(restored.edges().all(|e| restored.edge(e).fins.len() == 2));
            assert!(sew_sheets(&[&restored]).is_ok());
        }
    }
}

#[test]
fn closed_skins_and_regularized_radial_layers_roundtrip() {
    let frame = Frame::from_z(Vec3::new(2., -1., 3.), Vec3::new(1., 2., 3.)).unwrap();
    for solid in [
        sphere(&frame, 2.).unwrap(),
        torus(&frame, 3., 1.).unwrap(),
        block(&frame, 2., 3., 4.).unwrap(),
    ] {
        let skin = extract_sheet(&solid, &solid.faces().collect::<Vec<_>>()).unwrap();
        let step = write_text(&skin, Schema::Ap242).unwrap();
        assert!(step.contains("CLOSED_SHELL("));
        assert!(step.contains("SHELL_BASED_SURFACE_MODEL("));
        assert!(!step.contains("MANIFOLD_SOLID_BREP("));
        exchange(&skin);
        if skin.faces().count() == 1 {
            for d in [-3., -0.3, 0.3, 2.5] {
                exchange(&thicken_sheet(&skin, d).unwrap());
            }
        }
    }
}

#[test]
fn capped_sphere_collapse_roundtrips() {
    let ball = sphere(&Frame::world(), 2.).unwrap();
    for h in [-0.8, 0., 0.8] {
        let clip = block(&Frame::at(Vec3::Z * h), 6., 6., 4.).unwrap();
        let cut = intersect(&ball, &clip).unwrap();
        let f = cut
            .faces()
            .find(|&f| {
                matches!(
                    cut.surface(cut.face(f).surface.unwrap()).def.as_basic(),
                    Some(Surface::Sphere(_))
                )
            })
            .unwrap();
        let skin = extract_sheet(&cut, &[f]).unwrap();
        for d in [-3., -0.3, 0.3] {
            exchange(&thicken_sheet(&skin, d).unwrap());
        }
    }
}

#[test]
fn falsely_closed_sheet_with_open_edges_is_rejected() {
    let cube = block(&Frame::world(), 2., 3., 4.).unwrap();
    let patch = extract_sheet(&cube, &[cube.faces().next().unwrap()]).unwrap();
    let step = write_text(&patch, Schema::Ap242).unwrap();
    assert!(read_text(&step).is_ok());
    assert!(read_text(&step.replace("OPEN_SHELL(", "CLOSED_SHELL(")).is_err());
}

#[test]
fn apple_torus_requires_an_explicit_valid_pole_to_pole_seam() {
    let source = torus(&Frame::world(), 3., 1.).unwrap();
    let skin = extract_sheet(&source, &source.faces().collect::<Vec<_>>()).unwrap();
    let layer = thicken_sheet(&skin, 2.5).unwrap();
    let step = write_text(&layer, Schema::Ap242).unwrap();
    assert!(step.contains("SEAM_CURVE("));
    assert!(read_text(&step).is_ok());
    let turn = step
        .lines()
        .find(|line| line.contains("CARTESIAN_POINT") && line.contains("6.283185307179586"))
        .unwrap();
    let bad = step.replace(
        turn,
        &turn.replace("6.283185307179586", "3.141592653589793"),
    );
    assert!(read_text(&bad).is_err());
    let down = step
        .lines()
        .find(|line| line.contains("ORIENTED_EDGE") && line.contains(".F."))
        .unwrap();
    assert!(read_text(&step.replace(down, &down.replace(".F.", ".T."))).is_err());
}

#[test]
fn pole_seam_angular_error_must_fit_the_linear_budget() {
    let source = torus(&Frame::world(), 300., 100.).unwrap();
    let skin = extract_sheet(&source, &source.faces().collect::<Vec<_>>()).unwrap();
    let layer = thicken_sheet(&skin, 2500.).unwrap();
    let step = write_text(&layer, Schema::Ap242).unwrap();
    assert!(read_text(&step).is_ok());
    // Below the angular tolerance, but over the linear budget at the equator.
    let shifted = step.replace("6.283185307179586", "6.283185307188586");
    assert_ne!(shifted, step);
    assert!(read_text(&shifted).is_err());
}
