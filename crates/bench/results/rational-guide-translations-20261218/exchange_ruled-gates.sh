#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 32356262002eb809eff3d862304c79f604ac5a39 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 32356262002eb809eff3d862304c79f604ac5a39 && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example compatible_ruled_sheets -- .referee/compatible-ruled-sheets' 'test "$(git rev-parse HEAD)" = 32356262002eb809eff3d862304c79f604ac5a39 && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = 32356262002eb809eff3d862304c79f604ac5a39 && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/compatible-ruled-sheets-20261217/referee.py' 'test "$(git rev-parse HEAD)" = 32356262002eb809eff3d862304c79f604ac5a39 && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 32356262002eb809eff3d862304c79f604ac5a39 && test -z "$(git status --porcelain)"
echo RATIONAL_GUIDE_TRANSLATIONS_EXCHANGE_RULED_PASS
