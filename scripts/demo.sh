#!/usr/bin/env bash
# runs the test suite, then the demonstration match between idler.pbc and harvester.pbc
set -euo pipefail
cd "$(dirname "$0")/.."

step() {
    echo "== $*"
    if ! "$@"; then
        echo "demo: '$*' failed, stopping" >&2
        exit 1
    fi
}

step cargo test --locked
step cargo build --locked
step cargo run --locked --quiet -- match agents/idler.pbc agents/harvester.pbc
echo "demo: ok"
