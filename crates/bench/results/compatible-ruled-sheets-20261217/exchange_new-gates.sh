#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo run -p openkernel-bench --release --locked --example compatible_ruled_sheets -- .referee/compatible-ruled-sheets' '/usr/bin/python3 crates/bench/results/compatible-ruled-sheets-20261217/referee.py'
test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"
echo COMPATIBLE_RULED_EXCHANGE_NEW_PASS
