use openkernel_math::{Frame, Vec3};
use openkernel_model::{block, sphere, BooleanMode, BooleanOp, MeshMeasurementModel, Probe};

#[test]
fn experimental_measurement_does_not_replace_exact_or_default() {
    let body = sphere(&Frame::world(), 0.05).unwrap();
    let model = MeshMeasurementModel {
        volume: 1.,
        area: 1.,
        centroid: 1.,
    };
    let exact = BooleanMode::Exact.measure(&body).unwrap();
    assert_eq!(
        exact,
        BooleanMode::Exact.measure_with_mesh(&body, model).unwrap()
    );
    assert_eq!(exact, BooleanMode::ParasolidCompat.measure(&body).unwrap());
    let approximate = BooleanMode::ParasolidCompat
        .measure_with_mesh(&body, model)
        .unwrap();
    assert!(approximate.volume < exact.volume);
    assert!(approximate.area < exact.area);
    let zero = MeshMeasurementModel {
        volume: 0.,
        area: 0.,
        centroid: 0.,
    };
    assert_eq!(
        exact,
        BooleanMode::ParasolidCompat
            .measure_with_mesh(&body, zero)
            .unwrap()
    );
    assert!(BooleanMode::ParasolidCompat
        .measure_with_mesh(
            &body,
            MeshMeasurementModel {
                volume: f64::NAN,
                ..zero
            }
        )
        .is_err());
}

#[test]
fn mesh_reporting_respects_scale_and_translation() {
    let model = MeshMeasurementModel {
        volume: 0.01,
        area: 0.02,
        centroid: 0.03,
    };
    let origin = Vec3::new(0.3, -0.4, 0.5);
    let a = sphere(&Frame::world(), 0.05).unwrap();
    let b = sphere(&Frame::at(origin), 0.1).unwrap();
    let x = BooleanMode::ParasolidCompat
        .measure_with_mesh(&a, model)
        .unwrap();
    let y = BooleanMode::ParasolidCompat
        .measure_with_mesh(&b, model)
        .unwrap();
    assert!((y.volume / (8. * x.volume) - 1.).abs() < 1e-10);
    assert!((y.area / (4. * x.area) - 1.).abs() < 1e-10);
    assert!(y.centre.distance(origin + x.centre * 2.) < 1e-10);
}

#[test]
fn tolerant_vertices_and_face_traces_are_distinct_distance_targets() {
    for scale in [0.1, 1., 2.] {
        let rotation: f64 = 3e-5;
        let a = block(&Frame::world(), scale * 0.1, scale * 0.08, scale * 0.02).unwrap();
        let b = block(
            &Frame::new(
                scale * Vec3::new(0.0125, 0.008, 0.004),
                Vec3::Z,
                Vec3::new(rotation.cos(), rotation.sin(), 0.),
            )
            .unwrap(),
            scale * 0.075,
            scale * 0.064,
            scale * 0.024,
        )
        .unwrap();
        let body = BooleanMode::ParasolidCompat
            .apply(&a, &b, BooleanOp::Unite, &Default::default())
            .unwrap();
        let probe = Probe::new(&body).unwrap();
        let mut separated = 0;
        for v in body
            .vertices()
            .filter(|&v| body.vertex(v).tolerance.is_some())
        {
            let p = body.position(v);
            assert!(probe.nearest(p).distance < 1e-14);
            if probe.nearest_trim(p).distance > 1e-9 * scale {
                separated += 1;
            }
        }
        assert!(separated > 0, "scale={scale}");
    }
}
