# Noncircular mixed four-way networks

Source `aa0b78e8782951baeb2a9ad0e1452284182c33be` on `d7917c55e49c18bbca0f9f639e82a84d9867be42`. Full formatting, strict Clippy default/all-feature, workspace all-feature release tests (1122) and build passed.

Six new noncircular four-way cases (all-cylinder and alternating sphere/cylinder walls, three scale/poses) pass native topology, closed tessellation, sampled G1 contacts, XT exact round-trip and STEP native/independent OCCT single-solid readback. Fresh baseline accepts zero of six. Existing 27 networks, nine cylindrical-stop cases, six primary strips and 72 imported Boolean cases remain green; imported untimed result/input fields match the freshly rebuilt baseline exactly.

Intersection support acceleration is differentiated analytically. Local monotone quintic chart maps preserve native rail locus while matching geometric jets, and noncircular fits refine until sampled internal normals meet a stricter check than XT requires. Existing analytic-circle radius fitting is unchanged; every replay export still undergoes the unmodified XT checks. No tolerance relaxation or exporter bypass.

Scope remains bounded. These are development controls, not holdouts or independent reference-fillet equivalence. General five/six-way noncircular fans and arbitrary support surfaces are not established. See JSON reports and frozen probe sources for exact inputs and measurements.
