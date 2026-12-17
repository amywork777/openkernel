#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export CARGO_INCREMENTAL=0
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' 'cargo clippy --manifest-path python/Cargo.toml --all-targets --locked -- -D warnings' 'cargo clippy --manifest-path python/Cargo.toml --all-targets --all-features --locked -- -D warnings' '/tmp/openkernel-sheets-venv/bin/maturin build --manifest-path python/Cargo.toml --release --locked --interpreter /tmp/openkernel-sheets-venv/bin/python --out /tmp/openkernel-sheets-wheels' '/tmp/openkernel-sheets-venv/bin/python -m pip install --force-reinstall /tmp/openkernel-sheets-wheels/*.whl' '/tmp/openkernel-sheets-venv/bin/python -m pytest python/tests -q'
echo GUIDED_LOFTS_CORE4_PASS

test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"
