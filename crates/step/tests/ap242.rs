use openkernel_math::Frame;
use openkernel_model::cylinder;
use openkernel_step::{read_text, write_text, Schema};

#[test]
fn ap242_identifies_the_protocol_and_preserves_a_solid() {
    let body = cylinder(&Frame::world(), 0.02, 0.03).unwrap();
    let file = write_text(&body, Schema::Ap242).unwrap();
    assert!(file.contains(
        "FILE_SCHEMA(('AP242_MANAGED_MODEL_BASED_3D_ENGINEERING_MIM_LF {1 0 10303 442 1 1 4 }'));"
    ));
    assert!(file.contains("APPLICATION_PROTOCOL_DEFINITION('international standard','ap242_managed_model_based_3d_engineering',2013,"));
    assert!(file.contains("APPLICATION_CONTEXT('Managed model based 3d engineering')"));
    let parts = read_text(&file).unwrap();
    assert_eq!(parts.len(), 1);
    assert_eq!(parts[0].census(), body.census());
    assert_eq!(write_text(&parts[0], Schema::Ap242).unwrap(), file);
}

#[test]
fn tessellation_uses_the_exact_shapes_context_and_one_based_indices() {
    use openkernel_model::{tessellate, FacetOptions};
    use openkernel_step::{
        part21::{parse, Value::*},
        write_with_tessellation,
    };
    let body = cylinder(&Frame::world(), 1., 2.).unwrap();
    let mesh = tessellate(&body, &FacetOptions::default()).unwrap();
    let file = write_with_tessellation(&body, &mesh.points, &mesh.triangles).unwrap();
    let doc = parse(&file).unwrap();
    let entity = |name: &str| {
        let (&id, records) = doc.data.iter().find(|(_, rs)| rs[0].name == name).unwrap();
        (Ref(id), &records[0].args)
    };
    let (coords, args) = entity("COORDINATES_LIST");
    assert_eq!(args[1], Real(mesh.points.len() as f64));
    assert_eq!(
        args[2],
        List(
            mesh.points
                .iter()
                .map(|p| List(vec![Real(p.x), Real(p.y), Real(p.z)]))
                .collect()
        )
    );
    let (set, args) = entity("TRIANGULATED_SURFACE_SET");
    assert_eq!(args[1], coords);
    assert_eq!(args[2], Real(mesh.points.len() as f64));
    assert_eq!(&args[3..5], &[List(vec![]), List(vec![])]);
    assert_eq!(
        args[5],
        List(
            mesh.triangles
                .iter()
                .map(|tri| List(tri.iter().map(|&i| Real(f64::from(i) + 1.)).collect()))
                .collect()
        )
    );
    let (exact, brep) = entity("ADVANCED_BREP_SHAPE_REPRESENTATION");
    let (repr, tess) = entity("TESSELLATED_SHAPE_REPRESENTATION");
    assert_eq!(tess[1], List(vec![set]));
    assert_eq!(tess[2], brep[2]);
    assert_eq!(
        &entity("SHAPE_REPRESENTATION_RELATIONSHIP").1[2..],
        &[exact, repr]
    );
    assert_eq!(read_text(&file).unwrap()[0].census(), body.census());
    for bad in [vec![], vec![[0, 0, 1]], vec![[0, 1, u32::MAX]]] {
        assert!(write_with_tessellation(&body, &mesh.points, &bad).is_err());
    }
}
