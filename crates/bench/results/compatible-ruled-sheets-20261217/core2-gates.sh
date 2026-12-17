#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo test -p openkernel-model --all-features --release --locked --test reversed_centre_transition --test sheet_arrangements --test sheet_certificate --test sheet_closed_fields --test sheet_closed_offsets --test sheet_closed_variable_fields --test sheet_conical --test sheet_cylinder_rims --test sheet_focal --test sheet_global_certificate --test sheet_layers --test sheet_meridian_rims --test sheet_native_charts --test sheet_offset_certificate --test sheet_oriented_offsets'
echo COMPATIBLE_RULED_CORE2_PASS

test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"
