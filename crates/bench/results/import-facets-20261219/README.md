# Explicit AP242 faceted import, local evidence

This is not a publication receipt. Full source gates and the 512-case exact-import regression replay remain pending.

`read_tessellated` reads product triangle representations. `TessellatedMesh::to_faceted_solid` explicitly builds planar triangular faces from one closed, consistently wound manifold shell. It does not change `read_text`, weld nearby vertices, reconstruct analytic surfaces, fill holes or certify arbitrary global self-intersection. Faceted results never count as exact analytic imports.

FTC08's native triangle set independently matches the public OCP triangle extraction. Its exported faceted solid is OCP-valid, with 3,368 faces, 5,052 edges and 1,636 vertices. Volume is 0.0005032808198701526 m³ and area is 0.1914379122436447 m². Relative errors against the independent source-triangle sums are below 2e-15 for volume and 6e-16 for area. This is evidence for this particular mesh, not a general global-intersection guarantee.

The frozen fresh plan was registered before generation, and every production source hash still matched when opened. All 32 independently generated affine octahedra passed native mass and independent OCP validity/volume tests, including alternating winding. Maximum independent relative volume error was 7.90e-16. No production edits followed opening. Seven focused AP242 tests passed, including malformed index, open shell, duplicate triangle and inconsistent winding rejection.

Scripts retain their original local paths. From the worktree root, copy the `faceted-*` scripts and registration into `.referee/takeover/`, copy the included `mesh-probe/` directory to `.referee/takeover/mesh-probe/`, build it under the shared lock, and run with the OCP referee interpreter. The probe uses the public STEP tessellation and mass APIs and writes the explicit faceted STEP export. Fresh fixtures are original generated geometry, not downloaded source shapes. Full local inputs, exports and native logs remain in `.referee/takeover/faceted-fresh/`.

The five NIST trim failures have no supplied PCURVE entities; their fixed trim/support separation exceeds the unchanged repair budget. These are fixed-geometry repair limits, not a rejection of tolerant modeling. The next requested investigation is explicit per-edge uncertainty with unchanged geometry, classified separately as tolerant rather than strict. No tolerant policy is implemented or scored here.
