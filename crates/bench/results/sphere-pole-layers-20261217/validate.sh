#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
export PYO3_PYTHON=/tmp/openkernel-sheets-venv/bin/python
python3 crates/bench/results/practical-surfacing-20261216/gates.py \
 'git rev-parse HEAD' \
 'cargo fmt --all -- --check' \
 'cargo clippy --workspace --all-targets --locked -- -D warnings' \
 'cargo clippy --workspace --all-targets --all-features --locked -- -D warnings' \
 'cargo test --workspace --all-features --release --locked' \
 'cargo clippy --manifest-path python/Cargo.toml --all-targets --locked -- -D warnings' \
 '/tmp/openkernel-sheets-venv/bin/maturin build --manifest-path python/Cargo.toml --release --locked --interpreter /tmp/openkernel-sheets-venv/bin/python --out /tmp/openkernel-sheets-wheels' \
 '/tmp/openkernel-sheets-venv/bin/python -m pip install --force-reinstall /tmp/openkernel-sheets-wheels/*.whl' \
 '/tmp/openkernel-sheets-venv/bin/python -m pytest python/tests -q' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/sphere-pole-layers-20261217/holdout_generate.py' \
 '/usr/bin/python3 crates/bench/results/sphere-pole-layers-20261217/holdout_referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/sphere-pole-layers-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/sphere-pole-layers-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/translated-sheet-windows-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/translated-sheet-windows-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/sphere-meridian-rims-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/sphere-meridian-rims-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/sphere-polar-windows-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/sphere-polar-windows-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/closed-offsets-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/closed-offsets-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/oriented-layers-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/oriented-layers-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/conical-layers-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/conical-layers-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/variable-windows-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/variable-windows-20261217/referee.py' \
 '/tmp/openkernel-sheets-venv/bin/python crates/bench/results/torus-windows-20261217/generate.py' \
 '/usr/bin/python3 crates/bench/results/torus-windows-20261217/referee.py'
echo POLE_LAYERS_FULL_GATES_PASS
