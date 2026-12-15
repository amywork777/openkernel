# openkernel

A clean-room, open source boundary-representation (B-rep) CAD kernel in Rust.
The long-term goal is full `.x_t` compatibility: the same model, tolerances
and behaviour that the public Parasolid XT format reference describes.

The kernel includes analytic and NURBS geometry, topology checking,
booleans, blends, chamfers, offsets, sweeps, lofts, tessellation and mass
properties. See the [roadmap and limitations](ARCHITECTURE.md#8-roadmap)
and [measured workloads](BENCHMARKS.md).

## Round-trip a cylinder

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
| `crates/model` | `openkernel-model` | modelling operations and mass properties |
| `xt` | `openkernel-xt` | XT text reader and writer, with its corpus |
| `crates/step` | `openkernel-step` | STEP Part 21 exchange |
| `crates/corpus` | `openkernel-corpus` | generated test models |
| `crates/bench` | `openkernel-bench` | validated release measurements |
| `crates/openkernel` | `openkernel` | facade for math, geometry, topology, modelling and XT |

`ARCHITECTURE.md` explains the design and the roadmap, and lists what is not
done or not verified. `xt/README.md` lists what the XT reader and writer
support.

## Clean-room

openkernel is written only from public material: the publicly published XT
format reference, academic literature and permissively licensed open source.
No vendor binaries, SDKs, headers, licensed documentation or leaked code were
used. Every source is logged in `SOURCES.md`.

## External checks

The [Onshape referee](REFEREE.md) compares independently built solids,
XT and STEP imports and Parasolid version 12 text exports. Eleven
synthetic fixtures passed the live comparisons, including an off-centre
bore, two chamfered rims and a tilted pointed cone. A twelfth case
exercises a rational spline wall and records numerical differences.
A thirteenth passed its native and XT import measurements before a
rate limit interrupted the remaining checks. These tests cover a subset
of schema 12006.
Newer schemas and general interoperability remain unverified.

CI replays numerical measurements offline. Live tests create public
documents and require a separate opt-in. Only generated test parts
are uploaded.

## License

Apache-2.0. See `LICENSE` and `NOTICE`. Parasolid is a trademark of Siemens
Industry Software Inc. openkernel is not affiliated with or endorsed by
Siemens.
