#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"
git rev-parse HEAD
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/polar-constant-fields-20261217/generate.py' '/usr/bin/python3 crates/bench/results/polar-constant-fields-20261217/referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/closed-constant-fields-20261217/generate.py' '/usr/bin/python3 crates/bench/results/closed-constant-fields-20261217/referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/cylinder-rim-layers-20261217/generate.py' '/usr/bin/python3 crates/bench/results/cylinder-rim-layers-20261217/referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/torus-rim-layers-20261217/generate.py' '/usr/bin/python3 crates/bench/results/torus-rim-layers-20261217/referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/sphere-pole-layers-20261217/holdout_generate.py' '/usr/bin/python3 crates/bench/results/sphere-pole-layers-20261217/holdout_referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/sphere-pole-layers-20261217/generate.py' '/usr/bin/python3 crates/bench/results/sphere-pole-layers-20261217/referee.py' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/translated-sheet-windows-20261217/generate.py' '/usr/bin/python3 crates/bench/results/translated-sheet-windows-20261217/referee.py'
echo PERIODIC_REVOLUTIONS_CONTROLS1_PASS

test "$(git rev-parse HEAD)" = 9b78b7126fe50d4ae2817e083122bccdf600f157 && test -z "$(git status --porcelain)"
