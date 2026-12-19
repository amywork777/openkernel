#!/bin/bash
cd /tmp/openkernel-import-healing-takeover || exit 1
status=.referee/takeover/step-gates-detached.status
printf 'running\n' > "$status"
trap 'rc=$?; printf "exit %s\n" "$rc" > "$status"' EXIT
set -e
python3 .referee/takeover/cargo.py fmt --all -- --check
python3 .referee/takeover/cargo.py clippy -p openkernel-step --all-targets --all-features -- -D warnings
python3 .referee/takeover/cargo.py test -p openkernel-step --all-features --release
