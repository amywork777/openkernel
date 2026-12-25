# openkernel

A clean-room, open source boundary-representation (B-rep) CAD kernel in Rust.
The long-term goal is full `.x_t` compatibility: the same model, tolerances
and behaviour that the public Parasolid XT format reference describes.

The kernel includes analytic and NURBS geometry, topology checking,
booleans, blends, chamfers, offsets, drafts, sweeps, lofts, tessellation and mass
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

The Parasolid reference is the publicly published XT format document.
Other sources include academic literature and permissively licensed open
source. Project owners also supplied test ideas. No Parasolid binaries,
SDKs, headers, restricted documentation or leaked code were used. See
[the source register](SOURCES.md) for attribution and scope.

## External checks

The [referee results](REFEREE.md) cover 31 independent local OCCT builds
and their STEP exports, with 30 B-rep transfers back to OCCT per protocol.
The off-axis fillet uses a separate OpenKernel CSG round trip. See the
[STEP exchange notes](crates/step/README.md) for supported representations.
CI runs these black-box checks and replays historical Onshape
measurements offline. Onshape is reserved for Parasolid-specific
comparisons, including version 12 XT exchange. Only generated synthetic
fixtures may enter the public workspace. General interoperability
and newer XT schemas remain unverified.

## License

Apache-2.0. See `LICENSE` and `NOTICE`. Parasolid is a trademark of Siemens
Industry Software Inc. openkernel is not affiliated with or endorsed by
Siemens.

### Optional Rayon pool

Default builds use only the standard library for tessellation and exchange.
Enable the `rayon` feature on `openkernel` (model and XT), or on
`openkernel-model`, `openkernel-step` and `openkernel-xt` individually.
The locked Rayon release needs Rust 1.80 or later. Cargo example:

```sh
RAYON_NUM_THREADS=4 cargo bench --locked -p openkernel-bench --features rayon --bench tessellate
```

With this feature, tessellation and decoding independent bodies in large
files use the current Rayon pool. Call from `ThreadPool::install` to set
a per-application budget. Workers share immutable input. Mesh numbering,
body order and which import error is returned follow serial order.

Single bodies, part arrays with a single root block and dense assemblies
can use the pool from 256 KiB of unpacked XT records with consecutive
labels and supported fixed layouts. This includes flat assemblies that
interleave one transform with each instance and number them in separate
runs. Workers verify byte boundaries and destination labels. Sparse,
irregularly ordered and variable records use the general reader.
Within that reader, real pole and knot arrays of at least 16,384 values
can be decoded in parallel independently of record layout. Failed checks
replay serially. Validation and topology construction for one body still
run serially.

`model::draft_faces(&body, &faces, &neutral_plane, pull, angle)` adds
neutral-plane draft to planar walls and cylinders/cones parallel to pull.
Angles are radians; positive draft removes material along pull, widening
bores. The neutral plane is perpendicular to pull and holds its section
fixed. Selected walls, their shared edges, and vertices are rebuilt while
unselected supports remain fixed. The operation preserves topology and
rejects unsupported walls or collapses. It also supports negative angles
and adding draft to an already tapered wall.

`model::unite` can return touching solids as independently closed material
regions in one `BodyKind::Solid`. Exact line and circular contacts preserve
both boundaries and additive mass properties. XT preserves the body;
STEP represents the regions as separate solid roots in one assembly part.
Pinches within one material region use `BodyKind::General`: shared edges
carry ordered radial face uses, and shared vertices can join several fans.
Material and cavity regions remain distinct. These outward-oriented volume
boundaries support mass properties, queries, subsequent Booleans and XT
round trips. `Mesh::is_balanced()` checks their oriented triangle boundary;
`is_closed()` retains its stricter two-triangles-per-edge meaning.
`step::write_general_boundary` and `read_general_boundary` explicitly exchange
oriented faces and shared contact topology through AP214/AP242 non-manifold
surface representations. This boundary export does not encode material/void
regions or radial fin order; the imported General surface body has zero volume.
Use XT to preserve volume semantics. Ordinary STEP writers take a General body
that is one or more solids pinched only at points, with a vertex for each fan
of faces, and still reject the rest. `model::solid_faults` says why a body is
not a single manifold solid with complete edge geometry. Mixed-dimensional Booleans and offsets/blends on general bodies remain
unsupported.
