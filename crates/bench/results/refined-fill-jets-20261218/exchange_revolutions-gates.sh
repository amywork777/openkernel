#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export RUST_TEST_THREADS=4
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0' 'cargo run -p openkernel-bench --release --locked --example periodic_sheet_revolutions -- .referee/periodic-sheet-revolutions' 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0' 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0' '/usr/bin/python3 crates/bench/results/periodic-sheet-revolutions-20261217/referee.py' 'test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0'
test "$(git rev-parse HEAD)" = da0f31ec10d3ca2b155b6b19a839db013cbdfc80 && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = 73031d56c962a1ef56ff4c5bab62285f7fa315d0
echo COMBINED_REFINED_FILL_EXCHANGE_REVOLUTIONS_PASS
