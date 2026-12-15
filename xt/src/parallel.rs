//! Parallel fast path for large, densely numbered records.
//! Physical lines are unrelated to records. Candidate boundaries are
//! hints only: every worker must land exactly on the next byte AND label.
use crate::{multipart, nodes::Nodes, text::Reader, Field, Index, Node};
use rayon::prelude::*;

const BLOCK: usize = 128 * 1024;

// Use the same field readers as the general parser. Counted payloads,
// user fields and noncanonical body state go through it.
fn record(r: &mut Reader<'_>) -> Option<(Index, Node)> {
    let tag = r.number::<u32>().ok()?;
    match tag {
        10..=19
        | 29..=32
        | 38
        | 50..=54
        | 56
        | 59
        | 60
        | 67
        | 68
        | 70
        | 90
        | 91
        | 100
        | 124..=126
        | 133..=137
        | 141
        | 163
        | 184 => (),
        74 if r.number::<usize>().ok()? == 20 => (),
        _ => return None,
    }
    let i = r.number().ok()?;
    let node = Node::read(tag, r).ok()?;
    if let Node::Assembly { key, state, .. } | Node::Body { key, state, .. } = &node {
        if *key != 0 || *state != 1 {
            return None;
        }
    }
    Some((i, node))
}

// Flat assemblies from our writer store each transform just before
// its instance, while numbering the two runs independently. Infer the
// run length from the first pair only as a hint. All labels are checked
// against their actual destination slots before the table is published.
fn transform_count(text: &str) -> Option<usize> {
    let mut r = Reader(text);
    let (1, Node::Assembly { first: 2, .. }) = record(&mut r)? else {
        return None;
    };
    let (t, Node::Transform { owner: 2, .. }) = record(&mut r)? else {
        return None;
    };
    let (2, Node::Instance { transform, .. }) = record(&mut r)? else {
        return None;
    };
    let n = (t as usize).checked_sub(2)?;
    (transform == t && n > 0 && n <= text.len() / 28).then_some(n)
}

// One-based position in the stream for a given label.
fn position(label: Index, pairs: usize) -> usize {
    let i = label as usize;
    if i <= 1 || i > 2 * pairs + 1 {
        i
    } else if i <= pairs + 1 {
        2 * i - 1
    } else {
        2 * (i - pairs - 1)
    }
}

// Look for two consecutive records in a bounded window. Never scan
// arbitrarily far from the requested cut on malformed input.
fn boundary(text: &str, start: usize, pairs: usize) -> Option<(usize, usize)> {
    let window = &text[start..text.len().min(start + 4096)];
    for (offset, c) in window.bytes().take(2048).enumerate() {
        if !c.is_ascii_digit() {
            continue;
        }
        let mut r = Reader(&window[offset..]);
        if let Some((i, _)) = record(&mut r) {
            let index = position(i, pairs);
            if index > 1
                && record(&mut r)
                    .is_some_and(|(j, _)| index.checked_add(1) == Some(position(j, pairs)))
            {
                return Some((start + offset, index - 1));
            }
        }
    }
    None
}

pub(super) fn parse(text: &str) -> Option<(Nodes, Option<Vec<Index>>)> {
    if text.len() < 2 * BLOCK || rayon::current_num_threads() < 2 {
        return None;
    }
    // Slot 1 of a part array belongs to the root list, never a node.
    // Continuation blocks need the general reader's removal pass.
    let mut input = Reader(text);
    let roots = if text.starts_with("74 ") {
        input.number::<u32>().ok()?;
        let len = input.number().ok()?;
        if input.number::<Index>().ok()? != 1 {
            return None;
        }
        let (roots, 0) = multipart::read_roots(&mut input, len).ok()? else {
            return None;
        };
        Some(roots)
    } else {
        None
    };
    let skip = usize::from(roots.is_some());
    let text = input.0;
    if text.len() < 2 * BLOCK || !matches!(text.split_once(' ')?.0, "12" | "10") {
        return None;
    }
    let pairs = if skip == 0 && text.starts_with("10 ") {
        transform_count(text).unwrap_or(0)
    } else {
        0
    };
    let mut cuts = vec![(0, skip)];
    for start in (BLOCK..text.len() - BLOCK / 2).step_by(BLOCK) {
        cuts.push(boundary(text, start, pairs)?);
    }
    // Count the short suffix to determine the final table length.
    let (at, mut count) = boundary(text, text.len() - 4096, pairs)?;
    let mut tail = Reader(&text[at..]);
    while tail.0 != "1 0" {
        let (i, _) = record(&mut tail)?;
        count = count.checked_add(1)?;
        if position(i, pairs) != count {
            return None;
        }
    }
    cuts.push((text.len() - 3, count));
    // Reject sparse or adversarial labels before allocating anything
    // proportional to them. Even a loop has seven numeric fields.
    for pair in cuts.windows(2) {
        let n = pair[1].1.checked_sub(pair[0].1)?;
        if n == 0 || n > (pair[1].0 - pair[0].0) / 14 {
            return None;
        }
    }
    if 2 * pairs + 1 > count {
        return None;
    }
    let nodes = Nodes::try_dense(count, skip, |slots| {
        if pairs == 0 {
            return fill(text, &cuts, slots);
        }
        // Interleave unique references, never move whole records.
        let (root, rest) = slots.split_at_mut(1);
        let (instances, rest) = rest.split_at_mut(pairs);
        let (transforms, bodies) = rest.split_at_mut(pairs);
        let mut ordered: Vec<_> = root
            .iter_mut()
            .chain(
                transforms
                    .iter_mut()
                    .zip(instances)
                    .flat_map(|(t, i)| [t, i]),
            )
            .chain(bodies)
            .collect();
        fill(text, &cuts, &mut ordered)
    })?;
    Some((nodes, roots))
}

fn fill<S: std::borrow::BorrowMut<(Index, Option<Node>)> + Send>(
    text: &str,
    cuts: &[(usize, usize)],
    mut slots: &mut [S],
) -> Option<()> {
    let skip = cuts.first()?.1;
    let count = cuts.last()?.1;
    let mut jobs = Vec::with_capacity(cuts.len() - 1);
    for pair in cuts.windows(2) {
        let (chunk, rest) = slots.split_at_mut(pair[1].1 - pair[0].1);
        jobs.push((pair[0].0, pair[1].0, chunk));
        slots = rest;
    }
    jobs.into_par_iter().try_for_each(|(start, end, chunk)| {
        // Read the original suffix so a speculative cut can never
        // truncate a number and turn it into a valid shorter token.
        let mut r = Reader(&text[start..]);
        for entry in chunk {
            let (expected, slot) = entry.borrow_mut();
            let (i, mut node) = record(&mut r)?;
            if *expected != i {
                return None;
            }
            // Consecutive records cover skip+1..=count, so dangling pointers
            // can be resolved before publishing the finished table.
            node.resolve_pointers(|p| {
                if *p as usize > count || (*p as usize) <= skip {
                    *p = 0
                }
            });
            *slot = Some(node);
        }
        (text.len() - r.0.len() == end).then_some(())
    })
}

// Large pole nets can dominate a file containing only a few dozen
// records. Count separators before allocating, then decode directly
// into disjoint ranges. Never commit the reader position on a failed
// speculation, so the serial decoder still supplies the first error.
pub(super) fn reals(r: &mut Reader<'_>, len: usize) -> Option<Vec<f64>> {
    const VALUES: usize = 4096;
    if len < 4 * VALUES || rayon::current_num_threads() < 2 {
        return None;
    }
    let mut cuts = vec![0];
    let mut fields = 0;
    for (i, b) in r.0.bytes().enumerate() {
        if b == b' ' {
            fields += 1;
            if fields % VALUES == 0 || fields == len {
                cuts.push(i + 1);
            }
            if fields == len {
                break;
            }
        }
    }
    if fields != len {
        return None;
    }
    let mut out = vec![0.; len];
    out.par_chunks_mut(VALUES)
        .enumerate()
        .try_for_each(|(i, values)| {
            let mut reader = Reader(&r.0[cuts[i]..cuts[i + 1]]);
            for x in values {
                *x = f64::read(&mut reader).ok()?;
            }
            reader.0.is_empty().then_some(())
        })?;
    r.0 = &r.0[*cuts.last()?..];
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{text, write_text, Part};
    use openkernel_math::{Frame, Vec3};

    fn pool(n: usize) -> rayon::ThreadPool {
        rayon::ThreadPoolBuilder::new()
            .num_threads(n)
            .build()
            .unwrap()
    }

    #[test]
    fn interleaved_transforms_retain_file_labels() {
        use crate::{write_assembly, Assembly, Instance};
        use openkernel_math::{tol, Transform};
        let n = 5000u32;
        let file = write_assembly(&Assembly {
            parts: vec![openkernel_model::sphere(&Frame::world(), 0.3).unwrap()],
            size: tol::SIZE_BOX,
            resolution: tol::LINEAR,
            highest_id: 2 * n,
            instances: (1..=n)
                .map(|id| Instance {
                    id,
                    part: 0,
                    transform: Some((id + n, Transform::translation(Vec3::X * id as f64))),
                })
                .collect(),
        })
        .unwrap();
        let unpacked = text::unpack(&file).unwrap();
        let (Reader(payload), _) = Reader::start(&unpacked).unwrap();
        let (part, roots) = pool(1).install(|| Part::parse(&file)).unwrap();
        let parallel = pool(4);
        let decoded = parallel
            .install(|| parse(payload))
            .expect("interleaved assembly");
        assert_eq!(decoded, (part.nodes, roots));
        let bad = payload.replacen("100 5003 ", "100 5002 ", 1);
        assert_ne!(bad, payload);
        assert!(parallel.install(|| parse(&bad)).is_none());
    }

    #[test]
    fn dense_part_array_reserves_slot_one_and_preserves_roots() {
        let b = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
        let raw = write_text(&[&b; 128], &Default::default()).unwrap();
        let unpacked = text::unpack(&raw).unwrap();
        let (Reader(payload), _) = Reader::start(&unpacked).unwrap();
        let serial = pool(1);
        let parallel = pool(4);
        let (part, roots) = serial.install(|| Part::parse(&raw)).unwrap();
        assert_eq!(roots.as_ref().unwrap().len(), 128);
        let decoded = parallel
            .install(|| parse(payload))
            .expect("eligible part array");
        assert_eq!(decoded, (part.nodes, roots));
        let bad = payload.replacen("74 128 1 128 0 ", "74 128 1 128 1 ", 1);
        assert!(parallel.install(|| parse(&bad)).is_none());
    }

    #[test]
    fn parallel_reals_leave_following_fields_and_preserve_error_order() {
        use crate::spline::Array;
        let serial = pool(1);
        let parallel = pool(4);
        let n = 20001;
        let mut data = "-0 0.125 1.25e-22 ".repeat(n / 3);
        data.push_str("1 0");
        let mut r = Reader(&data);
        let direct = parallel.install(|| reals(&mut r, n)).unwrap();
        assert_eq!(r.0, "1 0");
        assert_eq!(direct[0].to_bits(), (-0.0f64).to_bits());
        for tag in [45, 128] {
            let read = |s: &str| Array::read(tag, n, &mut Reader(s));
            assert_eq!(
                parallel.install(|| read(&data)),
                serial.install(|| read(&data))
            );
            for bad in [
                data.replacen("0.125", "NaN", 1),
                format!("{}-3.14158e13 bad ", "0 ".repeat(n - 2)),
                "0 ".repeat(n - 1),
            ] {
                let error = || read(&bad).unwrap_err();
                assert_eq!(parallel.install(error), serial.install(error));
            }
        }
    }

    #[test]
    fn dense_single_body_matches_serial_records_and_rejects_false_boundaries() {
        let mut b = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
        for i in 0..10000 {
            b.add_point(Vec3::new(i as f64 / 100., 0., -1.));
        }
        let raw = write_text(&[&b], &Default::default()).unwrap();
        let unpacked = text::unpack(&raw).unwrap();
        let (Reader(payload), _) = Reader::start(&unpacked).unwrap();
        let serial = pool(1);
        let parallel = pool(4);
        let expected = serial.install(|| Part::read(&raw)).unwrap();
        let decoded = parallel
            .install(|| parse(payload))
            .expect("eligible dense body");
        assert_eq!(decoded, (expected.nodes, None));
        let imported = parallel.install(|| crate::read_text(&raw)).unwrap();
        openkernel_topo::compare(&b, &imported[0]).unwrap();

        let (at, _) = boundary(payload, BLOCK, 0).unwrap();
        let start = at + payload[at..].find(' ').unwrap() + 1;
        let end = start + payload[start..].find(' ').unwrap();
        for label in ["1", "4294967295", "4294967296"] {
            let mut bad = payload.to_string();
            bad.replace_range(start..end, label);
            assert!(parallel.install(|| parse(&bad)).is_none());
            let raw = text::wrap(bad.strip_suffix("1 0").unwrap()).unwrap();
            let error = || Part::read(&raw).unwrap_err();
            assert_eq!(serial.install(error), parallel.install(error));
        }
        assert!(parallel
            .install(|| parse(&payload[..payload.len() - 1]))
            .is_none());
    }
}
