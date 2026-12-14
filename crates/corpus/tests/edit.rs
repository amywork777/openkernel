use openkernel_corpus::{euler::*, signed_volume};
use openkernel_math::Frame;
use openkernel_model::block;
use openkernel_topo::{compare, Body};
use openkernel_xt::{read_text, write_text};

fn verify(b: &Body, counts: [usize; 3]) {
    let c = b.census();
    assert_eq!([c.faces, c.edges, c.vertices], counts);
    assert!((signed_volume(b).unwrap() - 24.).abs() < 1e-10);
    let file = write_text(&[b], &Default::default()).unwrap();
    compare(b, &read_text(&file).unwrap()[0]).unwrap();
}

#[test]
fn split_and_join() {
    let b = block(&Frame::world(), 2., 3., 4.).unwrap();
    let e = b.edges().next().unwrap();
    assert!(split_edge(&b, e, 1.).is_err());
    let edited = split_edge(&b, e, 0.25).unwrap();
    verify(&edited, [6, 13, 9]);
    let v = edited
        .vertices()
        .find(|&v| edited.edges_at(v).len() == 2)
        .unwrap();
    verify(&merge_edges(&edited, v).unwrap(), [6, 12, 8]);
    let f = b.faces().next().unwrap();
    let corners: Vec<_> = b
        .loop_(b.face(f).loops[0])
        .fins()
        .iter()
        .map(|&fin| b.fin_vertex(fin).unwrap())
        .collect();
    let edited = split_face(&b, f, corners[0], corners[2]).unwrap();
    verify(&edited, [7, 13, 8]);
    let e = edited
        .edges()
        .find(|&e| {
            edited
                .faces_of_edge(e)
                .iter()
                .all(|&f| edited.loop_(edited.face(f).loops[0]).fins().len() == 3)
        })
        .unwrap();
    verify(&merge_faces(&edited, e).unwrap(), [6, 12, 8]);
    verify(&b, [6, 12, 8]);
}

#[test]
fn tiled_cube_is_watertight() {
    let b = openkernel_corpus::tiled_cube(4).unwrap();
    let c = b.census();
    assert_eq!([c.faces, c.edges, c.vertices], [96, 192, 98]);
    assert!((signed_volume(&b).unwrap() - 1.).abs() < 1e-11);
    compare(
        &b,
        &read_text(&write_text(&[&b], &Default::default()).unwrap()).unwrap()[0],
    )
    .unwrap();
}
