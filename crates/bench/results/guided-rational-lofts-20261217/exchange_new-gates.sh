#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo run -p openkernel-bench --release --locked --example guided_rational_lofts -- .referee/guided-rational-lofts' '/usr/bin/python3 crates/bench/results/guided-rational-lofts-20261217/referee.py'
test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"
echo GUIDED_LOFTS_EXCHANGE_NEW_PASS
