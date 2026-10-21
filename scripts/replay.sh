#!/usr/bin/env bash
# plays a match twice and compares the transcript digests; without arguments,
# replays the demonstration match and also checks agents/demo-match.sha256
set -euo pipefail
cd "$(dirname "$0")/.."

if [ $# -ne 0 ] && [ $# -ne 2 ]; then
    echo "usage: scripts/replay.sh [FIRST.pbc SECOND.pbc]" >&2
    exit 2
fi
first="${1:-agents/idler.pbc}"
second="${2:-agents/harvester.pbc}"

digest() {
    local output
    if ! output="$(cargo run --locked --quiet -- match "$first" "$second")"; then
        echo "replay: palestre match $first $second failed, stopping" >&2
        exit 1
    fi
    printf '%s\n' "$output" | tail -n 1
}

one="$(digest)"
two="$(digest)"
if [ "$one" != "$two" ]; then
    printf 'replay: the two runs differ\n  %s\n  %s\n' "$one" "$two" >&2
    exit 1
fi
if [ $# -eq 0 ]; then
    expected="transcript sha256: $(tr -d '\r\n' < agents/demo-match.sha256)"
    if [ "$one" != "$expected" ]; then
        printf 'replay: digest differs from agents/demo-match.sha256\n  got      %s\n  expected %s\n' \
            "$one" "$expected" >&2
        exit 1
    fi
fi
echo "replay: ok, $one"
