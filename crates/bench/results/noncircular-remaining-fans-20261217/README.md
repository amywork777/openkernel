# Noncircular high-valence continuation

 Source `e9eefe150b287b33209bb497b68c593966e5e586` on `bf8e73ce283b5638b733fbfa6179675f3ef97a71`. Full fmt, strict default/all-feature workspace Clippy, all-feature release tests (1129) and build passed.

 Six new cases, all-cylinder five-way and alternating sphere/cylinder six-way fans at three scale/poses, pass native topology, closed tessellation, sampled G1 contacts, exact XT round-trip and native STEP plus independent OCCT valid single-solid readback. Baseline accepts zero of six. Previous 27 mixed networks, nine cylindrical-stop networks, six noncircular four-way networks, six prior mixed-five/cylinder-six networks and six primary controls remain green. Imported Boolean controls 72/72 match all untimed input/result fields against a fresh baseline exactly.

 Existing source edges and new cap connectors now have distinct continuation bounds. Source-edge guides are bounded by their measured source arc plus endpoint displacements, with length-scaled station density and a hard work budget. New connectors retain the short local bound. Acute corners beyond the old displacement cutoff must follow a signed radius-continuation path with bounded Newton steps, fixed Jacobian orientation and original residual tolerances; a distant direct root alone is not accepted. Arbitrary input NURBS remain excluded. No geometry tolerance relaxation or exporter bypass.

 This is bounded fixture evidence, not general arbitrary support solving or independent reference-fillet parity. Evidence is limited to the listed fixtures; it is not arbitrary-support solving, certified global intersection isolation or independent reference-fillet equivalence.
 