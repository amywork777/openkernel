#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 48d85c7ef6063a9a66d31238358779a4fffe72c5 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 48d85c7ef6063a9a66d31238358779a4fffe72c5 && test -z "$(git status --porcelain)"' '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/closed-fitted-windows-20261217/generate.py' 'test "$(git rev-parse HEAD)" = 48d85c7ef6063a9a66d31238358779a4fffe72c5 && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = 48d85c7ef6063a9a66d31238358779a4fffe72c5 && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/closed-fitted-windows-20261217/referee.py' 'test "$(git rev-parse HEAD)" = 48d85c7ef6063a9a66d31238358779a4fffe72c5 && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 48d85c7ef6063a9a66d31238358779a4fffe72c5 && test -z "$(git status --porcelain)"
echo UNPAIRED_COONS_EXCHANGE1C_PASS
