#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export RUST_TEST_THREADS=4
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0' 'cargo test -p openkernel-model --all-features --release --locked --test section_chart_blends --test reversed_centre_transition --test sheet_arrangements --test sheet_certificate --test sheet_closed_fields --test sheet_closed_offsets --test sheet_closed_variable_fields --test sheet_conical --test sheet_cylinder_rims --test sheet_focal --test sheet_global_certificate --test sheet_layers --test sheet_meridian_rims --test sheet_native_charts --test sheet_offset_certificate --test sheet_oriented_offsets' 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0'
test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0
echo COMBINED_REFINED_FILL_CORE2_PASS
