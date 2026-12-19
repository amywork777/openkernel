#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export RUST_TEST_THREADS=4
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = e76970a0aa585afd25746ff5c571de5e34a814c2 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = e76970a0aa585afd25746ff5c571de5e34a814c2 && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example periodic_sheet_revolutions -- .referee/periodic-sheet-revolutions' 'test "$(git rev-parse HEAD)" = e76970a0aa585afd25746ff5c571de5e34a814c2 && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = e76970a0aa585afd25746ff5c571de5e34a814c2 && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/periodic-sheet-revolutions-20261217/referee.py' 'test "$(git rev-parse HEAD)" = e76970a0aa585afd25746ff5c571de5e34a814c2 && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = e76970a0aa585afd25746ff5c571de5e34a814c2 && test -z "$(git status --porcelain)"
echo GUIDE_FAMILIES_EXCHANGE_REVOLUTIONS_PASS
