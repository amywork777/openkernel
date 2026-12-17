#!/bin/bash
set -euo pipefail
cd /Users/amyzhou/.codex/worktrees/62b9/openkernel
python3 crates/bench/results/practical-surfacing-20261216/gates.py 'test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"' 'git rev-parse HEAD' '/tmp/openkernel-sheets-venv/bin/python python/examples/practical_surfacing.py --out .referee/practical-examples' '/tmp/openkernel-sheets-venv/bin/python python/benchmarks/practical_surfacing.py --repeats 5' '/usr/bin/python3 crates/bench/results/practical-surfacing-20261216/occt-benchmark.py --repeats 5' '/usr/bin/python3 crates/bench/results/practical-surfacing-20261216/check-constraints.py'
test "$(git rev-parse HEAD)" = 50085a7b8fb9a0a6bb562e2762394f19980dcac1 && test -z "$(git status --porcelain)"
echo GUIDED_LOFTS_CONTROLS0_PASS
