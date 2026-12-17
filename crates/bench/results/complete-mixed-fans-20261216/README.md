# Complete mixed spherical fans

The frozen 27-case development plan now includes complete five- and six-way mixed networks. The six previously rejected mode-0 cases pass at all three scale and pose settings. The input plans and tolerances are unchanged.

The implementation reconstructs the remaining convex centre graph after the primary concave strip. Split corners use shared offset balls, and face-pair incidence determines the connecting strips and cap loops. Short extended or synthetic branches use explicit section guides, not invented physical intersection curves. A checked bidirectional continuation supplies every centre requested by the strip fitter.

Dispatch is limited to complete constant-radius continuations over positive spherical supports and one inward-oriented regular ring torus. Ambiguous incidence, nonlocal guides, singular sections, inconsistent forward/reverse roots and unsupported configurations reject transactionally. Retained smooth seam trims may shorten but may not extend beyond their original intervals except endpoint roundoff within the existing body tolerance.

Each endpoint ball is checked against its original local fan. Whole-branch feasibility uses supports shared by both endpoint cells. A stopping sheet local to one endpoint is not incorrectly imposed past a source G1 seam. These checks do not establish arbitrary trimmed-cell containment.

The evidence records native topology, closed meshes, sampled contact/G1 checks, STEP and XT round trips, independent OCCT STEP validity and volume readback, unchanged imported Boolean controls, and the primary-strip controls. Readback agreement is not equivalence to an independently constructed reference fillet. Branch continuation and geometric validation use finite sampled checks, not a certified solver for arbitrary supports.

See validation.json for exact source IDs, counts, errors and hashes. The receipt includes every frozen plan and native response, readback results, probe sources, executed scripts and complete gate logs. The scripts retain local workspace/cache paths and require adaptation on another machine, Rust and Python OCP. Export artifacts remain under .referee/mixed-frontier/forge-centre-gated, with their hashes in the readback results.

No external CAD service or Onshape calls were made. These are original offline development controls, not a parity holdout.

The imported Boolean comparison uses a freshly rebuilt 0038f7f baseline, the source onto which this change was rebased. All 72 untimed input/result rows match exactly. Comparing against the older pre-import-change receipt first failed because upstream fin-boundary mass integration changed volumes. No tolerance or comparison fields were relaxed.
