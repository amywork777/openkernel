//! Parallel fast path for large, densely numbered single bodies.
//! Physical lines are unrelated to records. Candidate boundaries are
//! hints only: every worker must land exactly on the next byte AND label.
use crate::{nodes::Nodes, text::Reader, Index, Node};
use rayon::prelude::*;

const BLOCK: usize = 128 * 1024;

// Use the same field readers as the general parser. Counted payloads,
// user fields, root arrays and noncanonical body state go through it.
fn record(r: &mut Reader<'_>) -> Option<(Index, Node)> {
    let tag = r.number::<u32>().ok()?;
    match tag {
        12..=19 | 29..=32 | 50..=54 | 70 | 133 => (),
        74 if r.number::<usize>().ok()? == 20 => (),
        _ => return None,
    }
    let i = r.number().ok()?;
    let node = Node::read(tag, r).ok()?;
    if tag == 12
        && !matches!(
            node,
            Node::Body {
                key: 0,
                state: 1,
                ..
            }
        )
    {
        return None;
    }
    Some((i, node))
}

// Look for two consecutive records in a bounded window. Never scan
// arbitrarily far from the requested cut on malformed input.
fn boundary(text: &str, start: usize) -> Option<(usize, usize)> {
    let window = &text[start..text.len().min(start + 4096)];
    for (offset, c) in window.bytes().take(2048).enumerate() {
        if !c.is_ascii_digit() {
            continue;
        }
        let mut r = Reader(&window[offset..]);
        if let Some((i, _)) = record(&mut r) {
            if i > 1 && record(&mut r).is_some_and(|(j, _)| i.checked_add(1) == Some(j)) {
                return Some((start + offset, i as usize - 1));
            }
        }
    }
    None
}

pub(super) fn parse(text: &str) -> Option<Nodes> {
    if text.len() < 2 * BLOCK || !text.starts_with("12 1 ") || rayon::current_num_threads() < 2 {
        return None;
    }
    let mut cuts = vec![(0, 0)];
    for start in (BLOCK..text.len() - BLOCK / 2).step_by(BLOCK) {
        cuts.push(boundary(text, start)?);
    }
    // Count the short suffix to determine the final table length.
    let (at, mut count) = boundary(text, text.len() - 4096)?;
    let mut tail = Reader(&text[at..]);
    while tail.0 != "1 0" {
        let (i, _) = record(&mut tail)?;
        count = count.checked_add(1)?;
        if i as usize != count {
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
    Nodes::try_dense(count, |mut slots| {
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
            for (expected, slot) in chunk {
                let (i, mut node) = record(&mut r)?;
                if *expected != i {
                    return None;
                }
                // Consecutive records cover 1..=count, so dangling pointers
                // can be resolved before publishing the finished table.
                node.resolve_pointers(|p| {
                    if *p as usize > count {
                        *p = 0
                    }
                });
                *slot = Some(node);
            }
            (text.len() - r.0.len() == end).then_some(())
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{text, write_text, Part};
    use openkernel_math::{Frame, Vec3};

    #[test]
    fn dense_single_body_matches_serial_records_and_rejects_false_boundaries() {
        let mut b = openkernel_model::block(&Frame::world(), 2., 3., 4.).unwrap();
        for i in 0..10000 {
            b.add_point(Vec3::new(i as f64 / 100., 0., -1.));
        }
        let raw = write_text(&[&b], &Default::default()).unwrap();
        let unpacked = text::unpack(&raw).unwrap();
        let (Reader(payload), _) = Reader::start(&unpacked).unwrap();
        let pool = |n| {
            rayon::ThreadPoolBuilder::new()
                .num_threads(n)
                .build()
                .unwrap()
        };
        let serial = pool(1);
        let parallel = pool(4);
        let expected = serial.install(|| Part::read(&raw)).unwrap();
        let decoded = parallel
            .install(|| parse(payload))
            .expect("eligible dense body");
        assert_eq!(decoded, expected.nodes);
        let imported = parallel.install(|| crate::read_text(&raw)).unwrap();
        openkernel_topo::compare(&b, &imported[0]).unwrap();

        let (at, _) = boundary(payload, BLOCK).unwrap();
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
