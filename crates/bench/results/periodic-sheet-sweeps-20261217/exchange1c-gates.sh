#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
test "$(git rev-parse HEAD)" = 5f174c0abf60cea89fc384f9508112ec026f160c && test -z "$(git status --porcelain)"
git rev-parse HEAD
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/closed-fitted-windows-20261217/generate.py' '/usr/bin/python3 crates/bench/results/closed-fitted-windows-20261217/referee.py'
echo PERIODIC_SWEEPS_EXCHANGE1C_PASS

test "$(git rev-parse HEAD)" = 5f174c0abf60cea89fc384f9508112ec026f160c && test -z "$(git status --porcelain)"
