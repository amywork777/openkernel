use openkernel_model::{Body, mass_properties};
pub fn exchange(body: &Body) {
    assert!(openkernel_topo::check(body).is_empty());
    let text = openkernel_xt::write_text(&[body], &Default::default()).unwrap();
    openkernel_topo::compare(body, &openkernel_xt::read_text(&text).unwrap()[0]).unwrap();
    let text = if body.edges().any(|e| body.edge(e).tolerance.is_some()) {
        openkernel_step::write_with_traces(body, openkernel_step::Schema::Ap242).unwrap()
    } else {
        openkernel_step::write_text(body, openkernel_step::Schema::Ap242).unwrap()
    };
    let read = openkernel_step::read_text(&text).unwrap().remove(0);
    assert!(openkernel_topo::check(&read).is_empty());
    let (a, b) = (
        mass_properties(body).unwrap(),
        mass_properties(&read).unwrap(),
    );
    assert!((a.volume - b.volume).abs() < 1e-7);
    assert!((a.area - b.area).abs() < 1e-7 * a.area.max(1.));
}
