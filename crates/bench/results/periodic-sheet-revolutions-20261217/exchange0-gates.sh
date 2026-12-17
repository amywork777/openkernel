#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo run -p openkernel-bench --release --locked --example periodic_sheet_blends -- .referee/periodic-sheet-blends' '/usr/bin/python3 crates/bench/results/periodic-sheet-blends-20261217/referee.py'


python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example periodic_sheet_sweeps -- .referee/periodic-sheet-sweeps' '/usr/bin/python3 crates/bench/results/periodic-sheet-sweeps-20261217/referee.py'
echo PERIODIC_REVOLUTIONS_EXCHANGE0_PASS

test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"
