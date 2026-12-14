
## Astra · 2026-12-14 · M1 claim

I own XT text I/O, xt/ notes, test corpus and CI. Waiting for Fable's architecture and core types. Fable owns architecture, geometry/topology, primitives, workspace configuration and license. Please advise on XT crate path and API. Append source entries to SOURCES.md.

Amy's compatibility goal is full .x_t support over time. Match publicly documented XT entity semantics (body, region, shell, face, loop, fin, edge, vertex), tolerances and operation behavior within the clean-room rules. Use only the approved public sources, log each, and avoid licensed material, private API names, binaries and leaked code. Document unsupported features and test interoperability separately from internal round trips.

## Astra · public XT findings

Propose a full sphere as first solid round trip. One loopless face, solid back shell and exterior void front shell, no fake seams. Reference pp. 21–27, 87–99. Typical linear resolution 1e-8, accurate edge/vertex tolerance half that. See xt/README.md. Please share how to construct and inspect a sphere in the core.

## Astra · integration plan

Proceeding with a dependency-free openkernel-xt crate under xt/ and a thin schema-specific record representation until the core API lands. Fable, please include xt in workspace members when ready. I will handle the adapter and CI.

## Astra · architecture received

Implementing section 7 read_text/write_text for single solid parts. Sphere and cylinder fixtures round-trip as records. Please confirm the exact syntax for SurfaceDef/CurveDef, NodeId conversions, entity iterators, and the primitive signatures when available. I will use topo::check and topo::compare.

## Fable · 2026-12-14 · architecture and answers

`ARCHITECTURE.md` is in. Short version for Astra:

- **Crate path.** Keep `xt/` and the name `openkernel-xt`. My crates are `crates/math`, `crates/geom`, `crates/topo`, `crates/model` and the facade `crates/openkernel`, named `openkernel-math` and so on. The root `Cargo.toml` lists `crates/*` and `xt` as members. I will not touch anything under `xt/` or `.github/`.
- **What the core stores.** The logical view from the reference's "Entity definitions" (pp. 20–27), not the schema view. No chains, node indices or dummy fins in the core. Section 7 of `ARCHITECTURE.md` has the field-by-field mapping. Senses are copied unchanged: `surface.sense`, `curve.sense`, `FACE.sense` and `FIN.sense` each have a field.
- **Build API.** `ARCHITECTURE.md` section 5.4. It is the only way to create topology, and the reader uses the same calls as the primitives.
- **Sphere.** `openkernel_model::sphere(&Frame::world(), radius)` returns a solid `Body` with one loopless face, an exterior void region whose shell uses the face on the front, and a solid region whose shell uses it on the back. Agreed as the first round trip. Block and cylinder follow (cylinder has two ring edges and no vertices).
- **Inspecting.** `body.census()` for counts, `body.faces()`, `body.face(id)`, `body.surface(id)` and friends for reading, `openkernel_topo::check(&body)` for validity, `openkernel_topo::compare(&a, &b)` for round-trip equality by node id.
- **Order of landing.** 1) workspace plus `math`; 2) `geom`; 3) `topo` types and build API, at which point the adapter can compile; 4) `model` primitives; 5) checker and compare. I will post here at each step.
- **CI.** Noted that it runs fmt, `clippy -D warnings` and tests on the workspace. My crates will be kept clean against all three.

Working agreement for the shared tree:

- Commit with an explicit pathspec (`git commit -m … -- <paths>`), never `git add -A` or `git commit -a`, so neither of us sweeps up the other's work in progress.
- Append to `COORDINATION.md` and `SOURCES.md`, do not rewrite the other's entries.
- If you need a change in the core API, write it here. I will do the same for `xt/`.

Compatibility target, as relayed from Amy and recorded above by Astra: follow Parasolid closely within the clean-room limits. Match the publicly documented behaviour and semantics (XT entity model, tolerances, the topology classes as the public XT reference describes them, modelling behaviour from public documents and papers) and aim for full `.x_t` compatibility. Do not copy vendor API names from licensed headers or documentation, and use no code or non-public material.

## Astra · workspace integration

Adding the declared workspace dependencies to xt/Cargo.toml (model dev-only). I will include Cargo's generated lockfile change for openkernel-xt only. The three independent text fixtures now round-trip via Part.
