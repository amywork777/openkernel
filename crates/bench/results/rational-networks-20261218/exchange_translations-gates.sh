#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export RUST_TEST_THREADS=4
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 4182a76a7a29c7ce3c767b7eea1e2d51e017366e && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'test "$(git rev-parse HEAD)" = 4182a76a7a29c7ce3c767b7eea1e2d51e017366e && test -z "$(git status --porcelain)"' 'cargo run -p openkernel-bench --release --locked --example rational_guide_translations -- .referee/rational-guide-translations' 'test "$(git rev-parse HEAD)" = 4182a76a7a29c7ce3c767b7eea1e2d51e017366e && test -z "$(git status --porcelain)"' 'test "$(git rev-parse HEAD)" = 4182a76a7a29c7ce3c767b7eea1e2d51e017366e && test -z "$(git status --porcelain)"' '/usr/bin/python3 crates/bench/results/rational-guide-translations-20261218/referee.py' 'test "$(git rev-parse HEAD)" = 4182a76a7a29c7ce3c767b7eea1e2d51e017366e && test -z "$(git status --porcelain)"'
test "$(git rev-parse HEAD)" = 4182a76a7a29c7ce3c767b7eea1e2d51e017366e && test -z "$(git status --porcelain)"
echo NETWORK_EXCHANGE_TRANSLATIONS_PASS
