#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example guided_rational_lofts -- .referee/guided-rational-lofts' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/guided-rational-lofts-20261217/referee.py' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"
echo NETWORK_EXCHANGE_GUIDED_PASS
