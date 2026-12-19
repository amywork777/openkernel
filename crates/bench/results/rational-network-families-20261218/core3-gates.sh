#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export RUST_TEST_THREADS=4
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 1ec0b331f7c27ca0ea431a18001a0b0b7269876b && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 1ec0b331f7c27ca0ea431a18001a0b0b7269876b && test -z "$(git status --porcelain)"' 'cargo test -p openkernel-model --all-features --release --locked --test sheet_rational_network_families --test sheet_rational_networks --test sheet_rational_multiple_guides --test sheet_rational_guide_shapes --test sheet_reversed_unclamped --test sheet_unclamped_parameters --test sheet_unpaired_rational_coons --test sheet_rational_guide_translations --test sheet_rational_boundaries --test sheet_compatible_ruled --test sheet_guided_rational_lofts --test sheet_periodic_revolutions --test sheet_periodic_sweeps --test sheet_periodic_blends --test sheet_periodic_lofts --test sheet_polar_fields --test sheet_pole_layers --test sheet_practical_contacts --test sheet_practical_edit --test sheet_practical_loft --test sheet_practical_sweep --test sheet_self_arrangements --test sheet_torus_rims --test sheet_translated_windows --test sheet_variable_windows --test spline_mesh --test sweep --test tangent_union --test tolerant --test tolerant_mass_quadrature --test touching --test transform --test wide_rims' 'test "$(git rev-parse HEAD)" = 1ec0b331f7c27ca0ea431a18001a0b0b7269876b && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 1ec0b331f7c27ca0ea431a18001a0b0b7269876b && test -z "$(git status --porcelain)"
echo NETWORK_FAMILIES_CORE3_PASS
