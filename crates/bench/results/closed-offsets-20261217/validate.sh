#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py \
 'cargo fmt --all -- --check' \
 'cargo test -p openkernel-model --release --locked --test sheet_closed_offsets' \
 'cargo clippy -p openkernel-model --all-targets --locked -- -D warnings' \
 'git add COORDINATION.md crates/model/src/sheet/curved.rs crates/model/tests/sheet_closed_offsets.rs python/tests/test_sheets.py crates/bench/results/closed-offsets-20261217 && git commit -m "fix(sheet): offset complete closed analytic supports"' \
 'git fetch origin && git rebase origin/main && git rev-parse HEAD' \
 'cargo fmt --all -- --check' \
 'cargo clippy --workspace --all-targets --locked -- -D warnings' \
 'cargo clippy --workspace --all-targets --all-features --locked -- -D warnings' \
 'cargo test --workspace --all-features --release --locked' \
 'cargo clippy --manifest-path python/Cargo.toml --all-targets --locked -- -D warnings' \
 '/tmp/openkernel-sheets-venv/bin/maturin build --manifest-path python/Cargo.toml --release --locked --interpreter /tmp/openkernel-sheets-venv/bin/python --out /tmp/openkernel-sheets-wheels' \
 '/tmp/openkernel-sheets-venv/bin/python -m pip install --force-reinstall /tmp/openkernel-sheets-wheels/*.whl' \
 '/tmp/openkernel-sheets-venv/bin/python -m pytest python/tests -q' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/closed-offsets-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/closed-offsets-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/oriented-layers-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/oriented-layers-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/conical-layers-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/conical-layers-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/variable-windows-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/variable-windows-20261217/referee.py'
echo CLOSED_OFFSETS_FULL_GATES_PASS
