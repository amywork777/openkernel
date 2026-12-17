#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
test "$(git rev-parse HEAD)" = 5f174c0abf60cea89fc384f9508112ec026f160c && test -z "$(git status --porcelain)"
git rev-parse HEAD
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'cargo run -p openkernel-bench --release --locked --example periodic_sheet_lofts -- .referee/periodic-sheet-lofts' '/usr/bin/python3 crates/bench/results/periodic-sheet-lofts-20261217/referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/fitted-field-windows-20261217/generate.py' '/usr/bin/python3 crates/bench/results/fitted-field-windows-20261217/referee.py'
echo PERIODIC_SWEEPS_EXCHANGE1A_PASS

test "$(git rev-parse HEAD)" = 5f174c0abf60cea89fc384f9508112ec026f160c && test -z "$(git status --porcelain)"
