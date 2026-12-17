#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo fmt --all -- --check' 'cargo clippy --workspace --all-targets --locked -- -D warnings' 'cargo clippy --workspace --all-targets --all-features --locked -- -D warnings' 'cargo test --workspace --exclude openkernel-model --all-features --release --locked' 'cargo test -p openkernel-model --all-features --release --locked --lib' 'cargo test -p openkernel-model --all-features --release --locked --doc'
echo COMPATIBLE_RULED_CORE0_PASS

test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"
