#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo test -p openkernel-model --all-features --release --locked --test sheet_compatible_ruled --test sheet_guided_rational_lofts --test sheet_periodic_revolutions --test sheet_periodic_sweeps --test sheet_periodic_blends --test sheet_periodic_lofts --test sheet_polar_fields --test sheet_pole_layers --test sheet_practical_contacts --test sheet_practical_edit --test sheet_practical_loft --test sheet_practical_sweep --test sheet_self_arrangements --test sheet_torus_rims --test sheet_translated_windows --test sheet_variable_windows --test spline_mesh --test sweep --test tangent_union --test tolerant --test tolerant_mass_quadrature --test touching --test transform --test wide_rims'
echo COMPATIBLE_RULED_CORE3_PASS

test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"
