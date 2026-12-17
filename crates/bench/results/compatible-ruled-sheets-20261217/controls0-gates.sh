#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' '/tmp/openkernel-sheets-venv/bin/python python/examples/practical_surfacing.py --out .referee/practical-examples' '/tmp/openkernel-sheets-venv/bin/python python/benchmarks/practical_surfacing.py --repeats 5' '/usr/bin/python3 crates/bench/results/practical-surfacing-20261216/occt-benchmark.py --repeats 5' '/usr/bin/python3 crates/bench/results/practical-surfacing-20261216/check-constraints.py'
test "$(git rev-parse HEAD)" = 3ddcbbee600789fc5cd437c93fcfcb8cc4b36060 && test -z "$(git status --porcelain)"
echo COMPATIBLE_RULED_CONTROLS0_PASS
