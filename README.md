# openkernel

A clean-room, open source boundary-representation (B-rep) CAD kernel in Rust.
The long-term goal is full `.x_t` compatibility: the same model, tolerances
and behaviour that the public Parasolid XT format reference describes.

Milestone 1 is done:

- the B-rep data model: body, region, shell, face, loop, fin, edge, vertex;
- analytic curves and surfaces (line, circle, ellipse, plane, cylinder, cone,
  sphere, torus) and NURBS curves and surfaces;
- primitive solids: block, cylinder and sphere;
- a checker that validates a body, and a comparison for round-trip tests;
- reading and writing XT text for a single analytic solid.

```rust
use openkernel::math::Frame;
use openkernel::model::cylinder;
use openkernel::topo::{check, compare};
use openkernel::xt::{read_text, write_text, WriteOptions};

let body = cylinder(&Frame::world(), 1.0, 3.0)?;   // 3 faces, 2 ring edges, no vertices
assert!(check(&body).is_empty());

let text = write_text(&[&body], &WriteOptions::default())?;
let read = read_text(&text)?;
compare(&body, &read[0])?;
```

```sh
cargo test --workspace
cargo run -p openkernel --example primitives -- /tmp/out   # writes block.x_t, cylinder.x_t, sphere.x_t
```

## Layout

| Path | Crate | Content |
| --- | --- | --- |
| `crates/math` | `openkernel-math` | vectors, frames, intervals, tolerances |
| `crates/geom` | `openkernel-geom` | curves and surfaces |
| `crates/topo` | `openkernel-topo` | the B-rep model, checker, compare |
| `crates/model` | `openkernel-model` | modelling operations: the primitives |
| `xt` | `openkernel-xt` | XT text reader and writer, with its corpus |
| `crates/openkernel` | `openkernel` | facade that re-exports the rest |

`ARCHITECTURE.md` explains the design and the roadmap, and lists what is not
done or not verified. `xt/README.md` lists what the XT reader and writer
support.

## Clean-room

openkernel is written only from public material: the publicly published XT
format reference, academic literature and permissively licensed open source.
No vendor binaries, SDKs, headers, licensed documentation or leaked code were
used. Every source is logged in `SOURCES.md`.

No file written by openkernel has yet been opened in Parasolid or in an
application built on it. Until someone does that, compatibility is a claim
about following the public reference, not a tested fact.

## License

Apache-2.0. See `LICENSE` and `NOTICE`. Parasolid is a trademark of Siemens
Industry Software Inc. openkernel is not affiliated with or endorsed by
Siemens.
