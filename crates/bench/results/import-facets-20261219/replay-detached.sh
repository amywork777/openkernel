#!/bin/bash
cd /tmp/openkernel-import-healing-takeover || exit 1
status=.referee/takeover/replay-detached.status
printf 'running\n' > "$status"
trap 'rc=$?; printf "exit %s\n" "$rc" > "$status"' EXIT
set -e
python3 .referee/takeover/cargo.py build --release -p openkernel-step --example import_corpus
python3 .referee/takeover/replay.py target/release/examples/import_corpus import-corpus/manifest.json .referee/takeover/candidate-512.json
python3 - <<'PY'
import json
from pathlib import Path
p=Path('.referee/takeover')
b=json.loads((p/'baseline-512.json').read_text());c=json.loads((p/'candidate-512.json').read_text())
print('BASELINE',b['summary']);print('CANDIDATE',c['summary'])
# Preserve full records for a paired audit, not just aggregate counts.
print('Completed full replay; paired per-case audit required before release')
PY
