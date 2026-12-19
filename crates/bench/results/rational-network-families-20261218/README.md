# Two rational network families: frozen baseline

Published source `919ca75d3fbfcf0db4714745689d4a2a5366828c`, before production edits: one compiled positive regression fails, one invalid-input regression passes, and 0/24 prescribed two-family networks are accepted. All input curves pass dense analytic position/D1/D2 checks before the constructor. All 24 independent SciPy area references converge under the unchanged 1e-9 threshold.

Scope: open families with proportional aligned rational weights within each family. Fixed position 1e-6, normalized jets and relative area 1e-7. No within-family varying denominators, periodic/closed networks, caps/solids or global certificate. Existing one-rational-family negative control will be updated only for its formerly unsupported constant-weight second family, retaining complete section/guide checks and all invalid-input coverage. No implementation or full candidate validation is claimed yet.

Local implementation preflight: 13 focused Rust tests, strict model Clippy, 24 native STEP/XT and independent SciPy/OCCT cases pass unchanged budgets. These focused results are not full publication evidence. The final fixture println! received formatting only; fixture-formatting.json and its patch retain both hashes and whitespace equivalence. Frozen input geometry and thresholds are unchanged.
