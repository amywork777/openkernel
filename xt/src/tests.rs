use crate::{Error, Material, Node, Part, Sense};

const SPHERE: &str = include_str!("../tests/corpus/sphere.x_t");

#[test]
fn translated_sphere() {
    let part = Part::read(SPHERE).unwrap();
    assert!(matches!(
        part.nodes[&8],
        Node::Sphere {
            center: [1., -2., 3.],
            radius: 2.5,
            owner: 7,
            sense: Sense::Positive,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&7],
        Node::Face {
            surface: 8,
            loops: 0,
            front: 5,
            back: 6,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&2],
        Node::Region {
            material: Material::Void,
            shell: 5,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&3],
        Node::Region {
            material: Material::Solid,
            shell: 6,
            ..
        }
    ));
    let written = part.write().unwrap();
    assert_eq!(Part::read(&written).unwrap(), part);
    assert_ne!(written, SPHERE);
}

#[test]
fn reject_broken_envelopes() {
    for file in [
        SPHERE.replace("12006", "16000"),
        SPHERE.replace("1 0\n", "1 2\n"),
        SPHERE.replace("53 8 ", "53 7 "),
        SPHERE.replace("2.5", "NaN"),
        SPHERE.replace("T74 20", "T74 21"),
        format!("{SPHERE}0"),
    ] {
        assert!(Part::read(&file).is_err(), "{file}");
    }
    assert!(matches!(
        Part::read(&SPHERE.replace("12006", "13006")),
        Err(Error::Unsupported(_))
    ));
}

const CYLINDER: &str = include_str!("../tests/corpus/cylinder.x_t");

#[test]
fn cylinder_has_two_ring_edges_and_a_reversed_bottom() {
    let part = Part::read(CYLINDER).unwrap();
    assert!(matches!(
        part.nodes[&9],
        Node::Cylinder {
            radius: 2.,
            axis: [0., 0., 1.],
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&7],
        Node::Face {
            sense: Sense::Negative,
            surface: 10,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&16],
        Node::Fin {
            other: 18,
            edge: 20,
            vertex: 0,
            sense: Sense::Positive,
            ..
        }
    ));
    assert!(matches!(
        part.nodes[&18],
        Node::Fin {
            other: 16,
            edge: 20,
            vertex: 0,
            sense: Sense::Negative,
            ..
        }
    ));
    assert_eq!(
        part.nodes
            .values()
            .filter(|n| matches!(n, Node::Edge { .. }))
            .count(),
        2
    );
    assert_eq!(Part::read(&part.write().unwrap()).unwrap(), part);
}

#[test]
fn reject_inconsistent_graphs() {
    for file in [
        SPHERE.replace("2.5", "-1"),
        SPHERE.replace("0 6 8 +", "0 5 8 +"),
        SPHERE.replace("19 3 2", "19 3 1"),
        SPHERE.replace("19 3 2 0 1 0", "19 3 2 0 1 2"),
        CYLINDER.replace("0 18 20 0 0 +", "0 16 20 0 0 +"),
        CYLINDER.replace("0 16 20 0 0 -", "0 16 20 0 0 +"),
        CYLINDER.replace("12 16 16", "12 0 16"),
        CYLINDER.replace("12 16 16", "12 16 19"),
        CYLINDER
            .replace("20 23 0 0 +", "20 23 0 0 -")
            .replace("23 18 0 21 0", "23 18 0 21 22"),
    ] {
        assert!(
            matches!(Part::read(&file), Err(Error::InvalidNode(..))),
            "{file}"
        );
    }
}

const BLOCK: &str = include_str!("../tests/corpus/block.x_t");

#[test]
fn box_has_three_incoming_fins_at_each_corner() {
    let part = Part::read(BLOCK).unwrap();
    for i in 48..56 {
        assert!(matches!(
            part.nodes[&i],
            Node::Vertex {
                tolerance: None,
                ..
            }
        ));
        assert_eq!(
            part.nodes
                .values()
                .filter(|n| matches!(n,Node::Fin{vertex,..} if *vertex==i))
                .count(),
            3
        );
    }
    assert_eq!(
        part.nodes
            .values()
            .filter(|n| matches!(n, Node::Line { .. }))
            .count(),
        12
    );
    assert_eq!(Part::read(&part.write().unwrap()).unwrap(), part);
}

#[test]
fn unresolved_pointer_is_null_but_an_entity_id_is_not_a_pointer() {
    let file = SPHERE
        .replace("53 8 6 0 7 0 0 0", "53 8 6 0 7 880 0 0")
        .replace("19 3 2 0 1 0 2", "19 3 2 0 1 990 2");
    assert_eq!(Part::read(&file).unwrap(), Part::read(SPHERE).unwrap());
    let broken = SPHERE.replace("0 6 8 +", "0 6 990 +");
    assert!(Part::read(&broken).is_err());
}

#[test]
fn reject_all_truncated_sphere_prefixes() {
    for end in 0..SPHERE.trim_end().len() {
        assert!(Part::read(&SPHERE[..end]).is_err(), "accepted {end} bytes");
    }
}

#[test]
fn writer_uses_changed_geometry_and_rejects_invalid_edits() {
    let mut part = Part::read(SPHERE).unwrap();
    let radius = 1.2345678901234567;
    if let Node::Sphere {
        radius: r, center, ..
    } = part.nodes.get_mut(&8).unwrap()
    {
        *r = radius;
        *center = [-4., 0., 1e-6];
    }
    let result = Part::read(&part.write().unwrap()).unwrap();
    assert!(
        matches!(result.nodes[&8], Node::Sphere{radius:r,center:[-4.,0.,1e-6],..} if r==radius)
    );
    if let Node::Sphere { axis, .. } = part.nodes.get_mut(&8).unwrap() {
        *axis = [1., 0., 0.];
    }
    assert!(matches!(part.write(), Err(Error::InvalidNode(8, _))));
}

#[test]
fn keep_both_signs_when_surface_and_face_are_reversed() {
    let reversed = SPHERE
        .replace("0 +1 -2", "0 -1 -2")
        .replace("8 +0 0", "8 -0 0");
    let part = Part::read(&reversed).unwrap();
    let result = Part::read(&part.write().unwrap()).unwrap();
    assert!(matches!(
        result.nodes[&8],
        Node::Sphere {
            sense: Sense::Negative,
            ..
        }
    ));
    assert!(matches!(
        result.nodes[&7],
        Node::Face {
            sense: Sense::Negative,
            ..
        }
    ));
}

#[test]
fn emitted_knot_codes_distinguish_uniform_clamped_and_piecewise_bezier() {
    use openkernel_geom::{KnotVector, NurbsCurve};
    use openkernel_math::Vec3;
    let mut body = crate::read_text(SPHERE).unwrap().remove(0);
    for expanded in [
        vec![0., 1., 2., 3., 4., 5., 6.],
        vec![0., 0., 0., 1., 2., 2., 2.],
        vec![0., 0., 0., 1., 1., 3., 3., 3.],
        vec![0., 0., 0., 1., 3., 3., 3.],
        vec![0., 1., 2., 3., 4., 5., 7.],
    ] {
        let poles = (0..expanded.len() - 3)
            .map(|i| Vec3::X * i as f64)
            .collect();
        let curve = NurbsCurve::new(2, KnotVector::new(expanded).unwrap(), poles, None).unwrap();
        body.add_curve(curve, Sense::Positive);
    }
    let file = crate::write_text(&[&body], &Default::default()).unwrap();
    let part = Part::read(&file).unwrap();
    let codes: Vec<_> = part
        .nodes
        .values()
        .filter_map(|n| match n {
            Node::CurveNet { kind, .. } => Some(*kind),
            _ => None,
        })
        .collect();
    assert_eq!(codes, [3, 4, 5, 6, 2]);
    openkernel_topo::compare(&body, &crate::read_text(&file).unwrap()[0]).unwrap();
}

#[test]
fn parameter_traces_follow_a_periodic_spline_wall_across_the_seam() {
    use openkernel_geom::{NurbsCurve, NurbsSurface, Surface};
    use openkernel_math::Vec3;
    let profile = NurbsCurve::segment(2. * Vec3::X, 2. * Vec3::X + 5. * Vec3::Z).unwrap();
    let wall = Surface::Nurbs(NurbsSurface::revolve(&profile, Vec3::ZERO, Vec3::Z).unwrap());
    let u = wall.u_range();
    let v = wall.v_range();
    let [a, b] = [u.interval.at(0.25), v.interval.at(0.25)];
    let expected = wall.point(a, b);
    for k in [-2., -1., 0., 1., 2.] {
        let uv = Vec3::new(
            a + k * u.period().unwrap_or(0.),
            b + k * v.period().unwrap_or(0.),
            0.,
        );
        let sample = crate::trace::on_surface(&wall, uv).unwrap();
        assert!(sample.distance(expected) < 1e-12);
    }
    assert!(u.period().is_some() || v.period().is_some());
}

#[test]
fn far_forward_reference_does_not_allocate_by_index_or_lose_order() {
    let file = SPHERE
        .replace("53 8 6", "53 2147483647 6")
        .replace("6 8 0 0 2", "6 2147483647 0 0 2")
        .replace("6 8 +0", "6 2147483647 +0");
    let expected = crate::read_text(SPHERE).unwrap();
    let copy = crate::read_text(&file).unwrap();
    openkernel_topo::compare(&expected[0], &copy[0]).unwrap();
    let first = crate::rewrite_text(&file).unwrap();
    assert_eq!(crate::rewrite_text(&first).unwrap(), first);
    let repeated = file.replace("14 7 5", "14 2147483647 5");
    assert!(crate::read_text(&repeated).is_err());
}

#[test]
fn common_numeric_fields_are_compact_and_exact() {
    use crate::records::Field;
    for value in [0., -0., 1., -1., 2., -12.5, f64::MIN_POSITIVE, f64::MAX] {
        let mut out = String::new();
        value.emit(&mut out).unwrap();
        if matches!(value, 0. | 1. | -1.) {
            assert_eq!(out, format!("{value} "));
        } else {
            assert_eq!(out, format!("{value:e} "));
        }
        let mut reader = crate::text::Reader(&out);
        assert_eq!(f64::read(&mut reader).unwrap().to_bits(), value.to_bits());
    }
    for value in (0u32..=11).chain([u32::MAX]) {
        let mut out = String::new();
        value.emit(&mut out).unwrap();
        assert_eq!(out, format!("{value} "));
    }
}

#[test]
fn only_an_isolated_fin_has_null_sense() {
    use crate::text::Reader;
    let parse = |s: &str| Node::read(17, &mut Reader(s));
    let isolated = parse("0 12 21 21 14 0 0 0 0 ?").unwrap();
    assert_eq!(isolated, parse("0 12 21 21 14 0 0 0 0 +").unwrap());
    let mut record = String::new();
    isolated.emit(21, None, &mut record).unwrap();
    assert_eq!(record, "17 21 0 12 21 21 14 0 0 0 0 ?");
    assert!(parse("0 12 21 21 14 22 13 0 0 ?").is_err());
}

#[test]
fn part_array_compacts_sparse_indices_without_reordering_the_records() {
    let body = crate::read_text(SPHERE).unwrap().remove(0);
    let file = crate::write_text(&[&body, &body], &Default::default()).unwrap();
    let (mut source, roots) = Part::parse(&file).unwrap();
    let mut roots = roots.unwrap();
    let expected = source.clone().extract(roots.clone()).unwrap();
    let old = std::mem::replace(&mut roots[0], u32::MAX);
    let root = source.nodes.remove(&old).unwrap();
    source.nodes.insert(u32::MAX, root);
    for node in source.nodes.values_mut() {
        node.resolve_pointers(|p| {
            if *p == old {
                *p = u32::MAX;
            }
        });
    }
    let bodies = source.extract(roots).unwrap();
    assert_eq!(bodies, expected);
    for part in bodies {
        assert_eq!(
            part.nodes.keys().next_back().copied(),
            Some(part.nodes.len() as u32)
        );
    }
}
