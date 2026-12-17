Complete ring-torus trim and extend windows now restore a closed analytic sheet rather than rejecting a chart that covers both periods. A partial source can be restored using any finite chart origin. The baseline records six full-period trim rejections before the fix.

Rust controls cover three scales, both orientations, three chart origins, trim and extend from a partial source, analytic area, loopless topology, preserved resolution, unchanged inputs and rejection of windows longer than one period. Eight Python parameter combinations exercise STEP and XT imports, restored-sheet round-trips and subsequent offsets.

Independent OCCT readback accepts all 24 restored torus sheets, 24 offsets and 24 single-solid layer controls. It checks restored area, orientation, sampled normal motion, offset area and layer volume against analytic values. The prior 24 closed offsets, 16 closed layers and 44 offset or layer-pair controls also pass. All budgets are unchanged and recorded in summary.json.

Formatting, both strict workspace Clippy modes, all-feature release Rust tests, Python Clippy and rebuilt-wheel Python tests pass. Source and actual counts are in summary.json; commands and results are in validation.log. Periodic NURBS, horn/spindle torus and arbitrary-support editing parity are not claimed. No performance claims are made.
