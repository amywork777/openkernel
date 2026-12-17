# Complete fitted torus support windows

Frozen baseline on a00b76d rejects all 24 complete periodic fitted support restorations with "complete doubly periodic support edit". The same shared rectangle path affects trim, extension back into unused support, and untrim.

The fix rebuilds a loopless face when both NURBS directions are periodic and the requested window spans one complete period in each direction. Geometry is reused, not refitted. Existing inheritance retains orientation, resolution and attributes. Over-period windows still reject.

The fixtures cover two scales, both orientations, two smooth nonconstant fields and all three operations. Extension and untrim start with an independently exported and reimported trimmed STEP patch. Each restored sheet is exported and read through both native STEP and XT paths, then used for an offset and single-solid layer.

The independent OCCT referee checks restored STEP validity, face orientation, 323 projected points and integrated area, plus offset displacement and parallel-surface area/layer-volume integrals. Independent Gauss orders 6 and 8 must converge within 1e-9 after dimensional normalization. Position budget is 1e-6; relative area and volume budgets remain 1e-7. These are local regular torus-like examples, not a general periodic-surface or global-intersection certificate.

Run generate.py with the rebuilt project wheel, then referee.py with the independent OCP Python. Baseline cases were frozen before the implementation changed. Full validation results will be recorded only after all required gates pass.
