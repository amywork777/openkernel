#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example rational_guide_translations -- .referee/rational-guide-translations' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/rational-guide-translations-20261218/referee.py' 'test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 8a580c0ed06d9acfac40398ffdd5356fd3c9d6ec && test -z "$(git status --porcelain)"
echo NETWORK_EXCHANGE_TRANSLATIONS_PASS
