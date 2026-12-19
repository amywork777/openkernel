#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export PATH=/Users/amyzhou/.cargo/bin:$PATH
export CARGO_INCREMENTAL=0 RUST_TEST_THREADS=4 PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 857a300a35051df5cdc65ad147a6d464b508b16c && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = d990a6697860187ceb6e0bc3c81e485bf25d94c8' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 857a300a35051df5cdc65ad147a6d464b508b16c && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = d990a6697860187ceb6e0bc3c81e485bf25d94c8' 'cargo test -p openkernel-model --all-features --release --locked --test sheet_polar_windows' 'test "$(git rev-parse HEAD)" = 857a300a35051df5cdc65ad147a6d464b508b16c && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = d990a6697860187ceb6e0bc3c81e485bf25d94c8'
test "$(git rev-parse HEAD)" = 857a300a35051df5cdc65ad147a6d464b508b16c && test -z "$(git status --porcelain)" && test "$(git rev-parse origin/main)" = d990a6697860187ceb6e0bc3c81e485bf25d94c8
echo POLAR_WINDOWS_CORE_POLAR_WINDOWS_PASS
