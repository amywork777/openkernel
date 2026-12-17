#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo fmt --all -- --check' 'cargo clippy --workspace --all-targets --locked -- -D warnings' 'cargo clippy --workspace --all-targets --all-features --locked -- -D warnings' 'cargo test --workspace --exclude openkernel-model --all-features --release --locked' 'cargo test -p openkernel-model --all-features --release --locked --lib' 'cargo test -p openkernel-model --all-features --release --locked --doc'
echo GUIDED_LOFTS_CORE0_PASS

test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"
