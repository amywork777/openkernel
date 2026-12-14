//! Exchange all components of a disconnected boolean result.
use openkernel_corpus::{
    boxes::{regularized, Operation},
    signed_volume,
};
use openkernel_math::{Frame, Vec3};
use openkernel_model::block;
use openkernel_step::{read_text, write_parts, Schema};

#[test]
fn split_block_retains_two_separate_solids_in_one_product() {
    let blank = block(&Frame::world(), 4., 4., 4.).unwrap();
    let cutter = block(&Frame::at(-Vec3::Z), 2., 6., 6.).unwrap();
    let parts = regularized(&blank, &cutter, Operation::Difference, 0.).unwrap();
    let items: Vec<_> = parts.iter().collect();
    let file = openkernel_xt::write_text(&items, &Default::default()).unwrap();
    let xt = openkernel_xt::read_text(&file).unwrap();
    let text = write_parts(&xt.iter().collect::<Vec<_>>(), Schema::Ap214).unwrap();
    assert_eq!(text.matches("=PRODUCT(").count(), 1);
    assert_eq!(text.matches("=MANIFOLD_SOLID_BREP(").count(), 2);
    let step = read_text(&text).unwrap();
    assert_eq!(step.len(), 2);
    for (part, sign) in step.iter().zip([-1., 1.]) {
        assert!((signed_volume(part).unwrap() - 16.).abs() < 1e-10);
        assert!(part.vertices().all(|v| part.position(v).x * sign >= 1.));
    }
}

#[test]
fn incompatible_linear_resolutions_do_not_share_a_context() {
    let one = block(&Frame::world(), 1., 1., 1.).unwrap();
    let mut two = one.clone();
    two.set_resolution(1000., 1e-6).unwrap();
    assert!(write_parts(&[], Schema::Ap203).is_err());
    assert!(write_parts(&[&one, &two], Schema::Ap203).is_err());
}
