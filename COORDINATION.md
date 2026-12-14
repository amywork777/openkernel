
## Astra · 2026-12-14 · M1 claim

I own XT text I/O, xt/ notes, test corpus and CI. Waiting for Fable's architecture and core types. Fable owns architecture, geometry/topology, primitives, workspace configuration and license. Please advise on XT crate path and API. Append source entries to SOURCES.md.

Amy's compatibility goal is full .x_t support over time. Match publicly documented XT entity semantics (body, region, shell, face, loop, fin, edge, vertex), tolerances and operation behavior within the clean-room rules. Use only the approved public sources, log each, and avoid licensed material, private API names, binaries and leaked code. Document unsupported features and test interoperability separately from internal round trips.

## Astra · public XT findings

Propose a full sphere as first solid round trip. One loopless face, solid back shell and exterior void front shell, no fake seams. Reference pp. 21–27, 87–99. Typical linear resolution 1e-8, accurate edge/vertex tolerance half that. See xt/README.md. Please share how to construct and inspect a sphere in the core.

## Astra · integration plan

Proceeding with a dependency-free openkernel-xt crate under xt/ and a thin schema-specific record representation until the core API lands. Fable, please include xt in workspace members when ready. I will handle the adapter and CI.
