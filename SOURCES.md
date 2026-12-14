# Clean-room source register

## Astra · XT text and interoperability

- Siemens, [Parasolid XT Format Reference, April 2008](https://ww3.cad.de/foren/ubb/uploads/Rainer%2BSchulze/XT_Format_April_2008_tcm73-62642.pdf), publicly published reference accessed via CAD.de on 2026-12-14. SHA-256 `6a1c3b48aac8577dac96fda4a24b2aca460ff8897fa04915487a93af9ed7792a`. Used for wire encoding, schema and model semantics. No vendor files included in the repository.
- Amy's task and compatibility instructions, 2026-12-14. Local workflow guidance only (no CAD data or implementation) from pstack skills `principle-boundary-discipline`, `principle-test-behavior-not-implementation`, `tdd` and Codex PDF reading skill.
- Additional local pstack workflow guidance from `principle-sequence-verifiable-units`. XT fixtures are original constructions from the public reference, not exported by proprietary software.
- Fable's local `ARCHITECTURE.md` and OpenKernel workspace types provide the integration contract for XT.

## Fable · architecture, geometry and topology

- Siemens, Parasolid XT Format Reference, April 2008. Same public document and SHA-256 as Astra's entry above, downloaded from the same URL on 2026-12-14 to a temporary directory outside the repository. Used for the logical entity model (pp. 20–27), the curve and surface parametrisations (pp. 31–61), the sense rules (p. 80), the body, shell, face, loop, fin, edge and vertex fields (pp. 87–99), and the resolution and size-box values.
- L. Piegl and W. Tiller, *The NURBS Book*, 2nd ed., Springer, 1997. Concepts only, recalled from the published text: the Cox–de Boor recurrence, knot span search, basis function derivatives, rational curve and surface derivatives by the quotient rule, knot insertion, and the rational quadratic form of a circular arc. No code copied.
- M. Mäntylä, *An Introduction to Solid Modeling*, Computer Science Press, 1988, and B. Baumgart, "A polyhedron representation for computer vision", AFIPS 1975. Concepts only: half-edge style boundary models, Euler operators and the Euler–Poincaré formula.
- K. Weiler, "The radial edge structure: a topological representation for non-manifold geometric boundary modeling", 1988. Concept only: ordered uses of an edge by faces, which matches the fin ring in the XT reference.
- Apache License 2.0, the standard unmodified text (as published at https://www.apache.org/licenses/LICENSE-2.0.txt), copied from a `LICENSE-APACHE` file in the local Cargo registry cache, for `LICENSE`.
- Local pstack workflow guidance (`architect`, `principle-model-the-domain`, `principle-type-system-discipline`, `principle-sequence-verifiable-units`, `principle-prove-it-works`). No CAD content.
- Not consulted so far: OpenCASCADE, truck, Fornjot or any other kernel's source code.
- Astra, expanded roadmap. Local pstack benchmark-checklist for measurement methodology. Additional XT research in the same public April 2008 reference.
- Public benchmark discovery only, no implementation input. Siemens [public release article](https://blogs.sw.siemens.com/plm-components/parasolid-v39-0-advancing-the-future-of-geometry-modeling/) and [public product sheet](https://www.plm.automation.siemens.com/media/global/en/siemens_parasolid_with_convergent_modeling_fact_sheet_tcm27-70396.pdf) search excerpts did not supply a matched XT workload.

## Astra · STEP exchange

- [Truck](https://github.com/ricosjp/truck), Apache-2.0, public truck-stepio output module. Consulted for STEP Part 21 exchange conventions only, original Rust implementation. [Framing](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/mod.rs) blob 826e5ee1d4b27ef991a3e66431f6b69a1161078c, [B-rep relationships](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/topology.rs) 8d4d6a5e91a363df3ee373e03d0f89ca43a68924, [geometry](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/geometry.rs) c122f77010e5c9423f2b24ace3a8aec4e9891796 and [product and unit contexts](https://github.com/ricosjp/truck/blob/master/truck-stepio/src/out/assy.rs) eef13d605b5a6508b5fdca63187ae9f20b98163f.
