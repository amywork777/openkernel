//! Replay a part and a shared product graph through both exchange formats.
use super::{block, check, cylinder, mass_properties, tessellate, Body, FacetOptions, Frame, Vec3};
use openkernel_math::Transform;
use openkernel_step::{self as step, Component::*, Schema};
use openkernel_xt as xt;

struct Stream(u64);
impl Stream {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e3779b97f4a7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58476d1ce4e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d049bb133111eb);
        z ^ (z >> 31)
    }
    fn vector(&mut self) -> Vec3 {
        let mut n = || self.next() as f64 / u64::MAX as f64 - 0.5;
        Vec3::new(n(), n(), n())
    }
    fn placement(&mut self) -> Transform {
        let angle = self.vector().x * std::f64::consts::TAU;
        match self.next() % 6 {
            0 => Transform::IDENTITY,
            1 => Transform::translation(self.vector()),
            _ => Transform::rotation(Vec3::ZERO, self.vector(), angle)
                .unwrap()
                .then(&Transform::translation(self.vector())),
        }
    }
}

fn graphs(body: Body, rng: &mut Stream, h: f64) -> (step::AssemblyGraph, xt::AssemblyGraph) {
    let parts = vec![
        body,
        block(&Frame::world(), h, 2. * h, h).unwrap(),
        cylinder(&Frame::world(), h * 0.3, h).unwrap(),
    ];
    let depth = (rng.next() % 4) as usize + 1;
    let mut step_defs = vec![];
    let mut xt_defs = vec![];
    for i in 0..depth {
        // First-use order keeps reindexed definitions directly comparable.
        let mut refs = if i == 0 {
            vec![Body(0), Body(1), Body(2)]
        } else {
            vec![Body((rng.next() % 3) as usize)]
        };
        if i + 1 < depth {
            refs.push(Assembly(i + 1));
        }
        if i == 0 {
            refs.push(if depth > 1 { Assembly(1) } else { Body(0) });
        }
        let mut row = vec![];
        let mut instances = vec![];
        for (j, part) in refs.into_iter().enumerate() {
            let mut transform = rng.placement();
            row.push(step::Instance { part, transform });
            let part = match part {
                Body(n) => xt::Component::Body(n),
                Assembly(n) => xt::Component::Assembly(n),
            };
            let id = 2 * j as u32 + 1;
            if rng.next() % 3 == 0 {
                transform =
                    transform.then(&Transform::reflection(Vec3::ZERO, rng.vector()).unwrap());
            }
            if rng.next() % 3 == 0 {
                transform =
                    transform.then(&Transform::scaling(Vec3::ZERO, 1. + rng.vector().z).unwrap());
            }
            instances.push(xt::Instance {
                id,
                part,
                transform: (transform != Transform::IDENTITY).then_some((id + 1, transform)),
            });
        }
        step_defs.push(row);
        xt_defs.push(xt::AssemblyDefinition {
            size: 1000.,
            resolution: 1e-8,
            highest_id: 2 * instances.len() as u32,
            instances,
        });
    }
    (
        step::AssemblyGraph {
            parts: parts.clone(),
            assemblies: step_defs,
        },
        xt::AssemblyGraph {
            parts,
            assemblies: xt_defs,
        },
    )
}

fn same_placement(a: Transform, b: Transform) {
    for p in [Vec3::ZERO, Vec3::X, Vec3::Y, Vec3::Z] {
        assert!(a.point(p).distance(b.point(p)) < 1e-12, "{a:?} != {b:?}");
    }
}

fn same_parts(parts: &[Body], copies: &[Body], native: bool) {
    // Flat STEP import returns one body per material region. Product-graph
    // import preserves their grouping within a part definition.
    if !native && parts.len() != copies.len() {
        let mut cursor = 0;
        for part in parts {
            let n = part
                .regions()
                .filter(|&r| part.region(r).solid)
                .count()
                .max(1);
            let group = &copies[cursor..cursor + n];
            cursor += n;
            let original = mass_properties(part).unwrap();
            let (mut volume, mut area, mut first) = (0., 0., Vec3::ZERO);
            let mut counts = [0; 3];
            for copy in group {
                assert_eq!(check(copy), []);
                let m = mass_properties(copy).unwrap();
                volume += m.volume;
                area += m.area;
                first += m.centre * m.volume;
                let c = copy.census();
                for (sum, n) in counts.iter_mut().zip([c.faces, c.edges, c.vertices]) {
                    *sum += n;
                }
            }
            let c = part.census();
            assert_eq!(counts, [c.faces, c.edges, c.vertices]);
            assert!((volume / original.volume - 1.).abs() < 1e-8);
            assert!((area / original.area - 1.).abs() < 1e-8);
            assert!((first / volume).distance(original.centre) < 1e-9);
        }
        assert_eq!(cursor, copies.len());
        return;
    }
    assert_eq!(parts.len(), copies.len());
    for (a, b) in parts.iter().zip(copies) {
        assert_eq!(check(b), []);
        if native {
            openkernel_topo::compare(a, b).unwrap();
        }
        let topology = |b: &Body| {
            let c = b.census();
            [
                c.regions, c.shells, c.faces, c.loops, c.fins, c.edges, c.vertices,
            ]
        };
        assert_eq!(topology(a), topology(b));
        let x = mass_properties(a).unwrap();
        let y = mass_properties(b).unwrap();
        assert!(
            (x.volume / y.volume - 1.).abs() < 1e-8
                && (x.area / y.area - 1.).abs() < 1e-8
                && x.centre.distance(y.centre) < 1e-9,
            "{x:?} != {y:?}"
        );
    }
}

fn emit(graph: &step::AssemblyGraph, i: usize, parent: Transform) {
    for instance in &graph.assemblies[i] {
        let world = instance.transform.then(&parent);
        match instance.part {
            Assembly(n) => emit(graph, n, world),
            Body(n) => {
                let body = &graph.parts[n];
                if body.regions().filter(|&r| body.region(r).solid).count() > 1 {
                    // OCCT exposes each placed solid separately. The flat
                    // roundtrip above already checked aggregate source mass
                    // and topology; report those individual kernel solids.
                    let text = step::write_text(body, Schema::Ap214).unwrap();
                    for piece in step::read_text(&text).unwrap() {
                        let m = mass_properties(&piece).unwrap();
                        let p = world.point(m.centre);
                        println!("{} {} {} {} {}", m.volume, m.area, p.x, p.y, p.z);
                    }
                } else {
                    let m = mass_properties(body).unwrap();
                    let p = world.point(m.centre);
                    println!("{} {} {} {} {}", m.volume, m.area, p.x, p.y, p.z);
                }
            }
        }
    }
}

// Multipart files are distinct from assemblies. Give every filler
// body a unique location so a change in root order is observable.
// Exercise both sides of the readers' parallel size threshold.
fn multipart(parts: &[Body], h: f64, schema: Schema, rng: &mut Stream) {
    let mut batch = parts.to_vec();
    let large = rng.next() % 8 == 0;
    if large {
        for i in 0..64 {
            let p = rng.vector() + Vec3::X * (i as f64 + 1.);
            batch.push(block(&Frame::at(p), h, h, h).unwrap());
        }
    }
    let count = batch.len();
    batch.rotate_left(rng.next() as usize % count);
    let refs: Vec<_> = batch.iter().collect();
    let native = xt::write_text(&refs, &Default::default()).expect("XT multipart export");
    let neutral = step::write_parts(&refs, schema).expect("STEP multipart export");
    if large {
        assert!(native.len() >= 128 * 1024 && neutral.len() >= 128 * 1024);
    }
    same_parts(
        &batch,
        &xt::read_text(&native).expect("XT multipart import"),
        true,
    );
    same_parts(
        &batch,
        &step::read_text(&neutral).expect("STEP multipart import"),
        false,
    );
}

pub(super) fn run(body: Body, seed: u64, h: f64) {
    let schema = [Schema::Ap203, Schema::Ap214, Schema::Ap242][(seed % 3) as usize];
    let mut rng = Stream(seed);
    let (s, x) = graphs(body, &mut rng, h);
    multipart(&s.parts, h, schema, &mut rng);
    let b = &s.parts[0];
    let native = xt::write_text(&[b], &Default::default()).expect("XT body export");
    let neutral = step::write_text(b, schema).expect("STEP body export");
    for (copy, is_xt) in [
        (xt::read_text(&native).expect("XT body import"), true),
        (step::read_text(&neutral).expect("STEP body import"), false),
    ] {
        same_parts(&s.parts[..1], &copy, is_xt);
        for body in &copy {
            let mesh = tessellate(body, &FacetOptions::new(h * 0.001, 0.16)).unwrap();
            assert!(mesh.is_closed(), "open imported mesh, XT={is_xt}");
        }
    }
    let mut native = xt::write_graph(&x).expect("XT graph export");
    let mut neutral = step::write_graph(&s, schema).expect("STEP graph export");
    for pass in 0..2 {
        let a = xt::read_graph(&native).expect("XT graph import");
        let b = step::read_graph(&neutral).expect("STEP graph import");
        same_parts(&x.parts, &a.parts, true);
        same_parts(&s.parts, &b.parts, false);
        assert_eq!(x.assemblies.len(), a.assemblies.len());
        assert_eq!(s.assemblies.len(), b.assemblies.len());
        for (u, v) in x.assemblies.iter().zip(&a.assemblies) {
            assert_eq!(
                (u.size, u.resolution, u.highest_id),
                (v.size, v.resolution, v.highest_id)
            );
            assert_eq!(u.instances.len(), v.instances.len());
            for (j, k) in u.instances.iter().zip(&v.instances) {
                assert_eq!(
                    (j.id, j.part, j.transform.map(|p| p.0)),
                    (k.id, k.part, k.transform.map(|p| p.0))
                );
                if let (Some((_, t)), Some((_, r))) = (j.transform, k.transform) {
                    same_placement(t, r);
                }
            }
        }
        for (u, v) in s.assemblies.iter().zip(&b.assemblies) {
            assert_eq!(u.len(), v.len());
            for (j, k) in u.iter().zip(v) {
                assert_eq!(j.part, k.part);
                same_placement(j.transform, k.transform);
            }
        }
        if pass == 0 {
            native = xt::write_graph(&a).unwrap();
            neutral = step::write_graph(&b, schema).unwrap();
        }
    }
    // The referee sees the second-generation STEP and the original world moments.
    emit(&s, 0, Transform::IDENTITY);
    print!("{neutral}");
}
