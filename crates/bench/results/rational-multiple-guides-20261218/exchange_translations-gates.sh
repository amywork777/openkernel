#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 61ddd7f58c7f80ead4fced00d40887e5a6c0e766 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 61ddd7f58c7f80ead4fced00d40887e5a6c0e766 && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example rational_guide_translations -- .referee/rational-guide-translations' 'test "$(git rev-parse HEAD)" = 61ddd7f58c7f80ead4fced00d40887e5a6c0e766 && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = 61ddd7f58c7f80ead4fced00d40887e5a6c0e766 && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/rational-guide-translations-20261218/referee.py' 'test "$(git rev-parse HEAD)" = 61ddd7f58c7f80ead4fced00d40887e5a6c0e766 && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 61ddd7f58c7f80ead4fced00d40887e5a6c0e766 && test -z "$(git status --porcelain)"
echo MULTIPLE_GUIDE_EXCHANGE_TRANSLATIONS_PASS
