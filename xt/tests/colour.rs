use openkernel_topo::compare;
use openkernel_xt::{read_coloured, read_text, write_coloured, Colour};

fn sphere() -> String {
    include_str!("corpus/sphere.x_t")
    .replace("12 1 6 0","12 1 7 0")
    .replace("14 7 5 0","14 7 5 11")
    .replace("4 0 20 8", "4 1 20 8")
    .replace("T74 20 10 0 0\n 0 ", "T74 20 10 1 0\n 11 ")
    .replace(" 0 0 0 0 1 0\n", " 0 0 0 0 81 1 11 7 12 7 0 0 0 0 13\n 80 1 12 0 14 8001 0 0 0 0 3 5 0 0 0 FFFFTFTFFFFFFF2\n 83 3 13 0.5 0.125 1 79 15 14 SDL/TYSA_COLOUR1 0\n")
}

#[test]
fn face_colour_and_independent_parts() {
    let file = sphere();
    let (body, colours) = read_coloured(&file).unwrap().remove(0);
    assert_eq!(
        colours,
        [Colour {
            id: 7,
            owner: 5,
            rgb: [0.5, 0.125, 1.]
        }]
    );
    let annotated = read_text(&file).unwrap().remove(0);
    let out = openkernel_xt::write_text(&[&annotated], &Default::default()).unwrap();
    let restored = read_text(&out).unwrap().remove(0);
    openkernel_topo::compare(&annotated, &restored).unwrap();
    assert_eq!(
        annotated.attributes().count(),
        restored.attributes().count()
    );
    assert_eq!(annotated.groups().count(), restored.groups().count());
    let parts = [(&body, colours.as_slice()), (&body, &[])];
    let text = write_coloured(&parts, &Default::default()).unwrap();
    let decoded = read_coloured(&text).unwrap();
    assert_eq!(decoded.len(), 2);
    for (i, (part, c)) in decoded.iter().enumerate() {
        compare(&body, part).unwrap();
        assert_eq!(c, parts[i].1);
    }
}

#[test]
fn check_owners_definition_and_values() {
    for (a, b) in [
        ("11 7 12 7", "11 7 12 8"),
        ("11 7 12 7", "11 6 12 7"),
        ("0.5 0.125", "1.1 0.125"),
        ("8001", "8017"),
        ("11 7 12 7 0 0 0", "11 7 12 7 0 0 11"),
        ("14 7 5 11", "14 7 5 0"),
    ] {
        assert!(read_coloured(&sphere().replace(a, b)).is_err(), "{a}");
    }
}

#[test]
fn long_edge_chain_and_stale_owners() {
    let b = read_text(include_str!("corpus/block.x_t"))
        .unwrap()
        .remove(0);
    let colours: Vec<_> = b
        .edges()
        .enumerate()
        .map(|(k, e)| Colour {
            id: 500 + k as u32,
            owner: b.edge(e).node_id.get(),
            rgb: [0., k as f64 / 12., 1.],
        })
        .collect();
    let save = |c: &[Colour]| write_coloured(&[(&b, c)], &Default::default());
    let file = save(&colours).unwrap();
    let (copy, table) = read_coloured(&file).unwrap().remove(0);
    compare(&b, &copy).unwrap();
    assert_eq!(table, colours);
    let mut bad = colours.clone();
    bad[1].owner = bad[0].owner;
    assert!(save(&bad).is_err());
    bad[1].owner = 9999;
    assert!(save(&bad).is_err());
    bad[1] = colours[1];
    bad[1].id = bad[0].id;
    assert!(save(&bad).is_err());
}

#[test]
fn repeated_rewriting_does_not_accumulate_file_offsets() {
    let (b, table) = read_coloured(&sphere()).unwrap().remove(0);
    let items = vec![(&b, table.as_slice()); 24];
    let file = write_coloured(&items, &Default::default()).unwrap();
    let canonical = openkernel_xt::rewrite_text(&file).unwrap();
    let second = openkernel_xt::rewrite_text(&canonical).unwrap();
    assert!(
        canonical == second,
        "{} to {} bytes",
        canonical.len(),
        second.len()
    );
    for (copy, data) in read_coloured(&second).unwrap() {
        compare(&b, &copy).unwrap();
        assert_eq!(table, data);
    }
}

#[test]
fn colour_and_group_membership_share_an_owner_list() {
    let file = sphere()
        .replace("12 1 7 0", "12 1 8 21")
        .replace("81 1 11 7 12 7 0 0", "81 1 11 7 12 7 22 0")
        .replace(
            "COLOUR1 0",
            "COLOUR90 21 8 0 1 0 0 2 22 91 22 0 21 7 0 11 0 0 1 0",
        );
    let canonical = openkernel_xt::rewrite_text(&file).unwrap();
    assert_eq!(openkernel_xt::rewrite_text(&canonical).unwrap(), canonical);
    assert!(openkernel_xt::rewrite_text(&file.replace("21 7 0 11 0", "21 7 0 0 0")).is_err());
}

#[test]
fn generated_trims_avoid_reserved_colour_ids_on_shared_lines() {
    let mut b = read_text(include_str!("corpus/block.x_t"))
        .unwrap()
        .remove(0);
    let edge = b.edges().next().unwrap();
    let [a, z] = b.edge_ends(edge).unwrap().map(|v| b.position(v));
    let (split, _) = b.split_edge(edge, a.lerp(z, 0.5));
    b.set_vertex_tolerance(split, Some(1e-5)).unwrap();
    let colour = Colour {
        id: b.highest_node_id() + 1,
        owner: b.edge(edge).node_id.get(),
        rgb: [1., 0.2, 0.5],
    };
    let colours = [colour];
    let file = write_coloured(&[(&b, &colours)], &Default::default()).unwrap();
    let (part, attributes) = read_coloured(&file).unwrap().remove(0);
    compare(&b, &part).unwrap();
    assert_eq!(attributes, colours);
}

#[test]
fn version_twelve_owner_flags_follow_actions_directly() {
    let file = sphere()
        .replace("3 5 0 0 0 FFFF", "3 5 0 0 FFFF")
        .replace("1 0 1 1 6 8", "1 0 1 2 6 8");
    let body = read_text(&file).unwrap().remove(0);
    let out = openkernel_xt::write_text(&[&body], &Default::default()).unwrap();
    assert!(out.replace('\n', "").contains("8001 0 0 0 0 3 5 0 0 FFFF"));
    compare(&body, &read_text(&out).unwrap()[0]).unwrap();
    assert!(read_text(&file.replace("1 0 1 2 6 8", "1 0 1 3 6 8")).is_err());
}
