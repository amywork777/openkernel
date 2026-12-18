#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = bd28efc40decff00e76ac0ff60e4d42921069f59 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = bd28efc40decff00e76ac0ff60e4d42921069f59 && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example rational_boundary_sheets -- .referee/rational-boundary-sheets' 'test "$(git rev-parse HEAD)" = bd28efc40decff00e76ac0ff60e4d42921069f59 && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = bd28efc40decff00e76ac0ff60e4d42921069f59 && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/rational-boundary-sheets-20261217/referee.py' 'test "$(git rev-parse HEAD)" = bd28efc40decff00e76ac0ff60e4d42921069f59 && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = bd28efc40decff00e76ac0ff60e4d42921069f59 && test -z "$(git status --porcelain)"
echo REVERSAL_EXCHANGE_COONS_PASS
