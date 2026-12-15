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
