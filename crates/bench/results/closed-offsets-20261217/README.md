Complete spherical and regular ring-torus sheet offsets now rebuild a closed analytic face instead of requiring trim wires. The twelve baseline inward, outward and zero-offset calls all failed on the prior release wheel.

The new Rust regressions check three scales, translated and rotated supports, both face orientations and both support-entity senses. They verify sampled normal motion, exact analytic area, closed topology, face attributes, resolution and unchanged inputs. Collapse, horn, spindle and nonfinite offsets remain rejected.

Eight Python parameter combinations cover STEP and XT imports and offset round-trips. Independent OCCT readback accepts all 24 offset sheets and 16 single-solid layer controls, checking orientation, sampled normal displacement, analytic area and analytic volume at the unchanged budgets recorded in summary.json. The previous 44 offset or layer-pair controls also pass.

Full formatting, default and all-feature strict Rust Clippy, workspace all-feature release tests, Python Clippy and rebuilt-wheel Python tests pass. Source and measured results are in summary.json and validation.log. No performance or general surfacing-parity claim is made. OCCT is used only as an independent referee.
