# palestre

deterministic stack virtual machine for .pbc bytecode, with a TCP execution server (annex K) and a local match between two agents

- subject : SUJET.md
- spec : SPEC-PBC-v1.md (the spec wins if they disagree)

## requirements

- git
- rust stable with cargo, rustfmt and clippy : install with rustup from https://rustup.rs
- internet for the first build only, to download the dependencies

## setup

    git clone https://github.com/dilaneeshvaran/rusted-palestre.git
    cd rusted-palestre
    cargo build --locked

the binary is target/debug/palestre (palestre.exe on windows)
run every command below from the project root

## commands

    cargo run --locked -- --help

everything after -- goes to palestre, not to cargo

run one program locally, in a world of one empty cell :

    cargo run --locked -- run agents/harvester.pbc
    cargo run --locked -- run agents/harvester.pbc --repeat 3 --transcript

- --repeat N : plays N turns, each one keeps the memory of the previous one
- --transcript : prints every SENSE, ACT and RAND callback with its answer

play the demo match :

    cargo run --locked -- match agents/idler.pbc agents/harvester.pbc

expected end : turn 40, winner: agent 1

start the server (stop with Ctrl+C, use 0.0.0.0:9000 to accept other machines) :

    cargo run --locked -- exec --listen 127.0.0.1:9000

in a second terminal, run a program through the server :

    cargo run --locked -- client 127.0.0.1:9000 agents/harvester.pbc

the output is the same as run ; client also accepts --repeat and --transcript

## tests

    cargo test --locked

the same checks as the ci :

    cargo fmt --all -- --check
    cargo clippy --locked --all-targets -- -D warnings
    cargo test --locked
    cargo build --locked

fuzzing needs nightly and linux : see fuzz/README.md

## demo and replay

windows :

    powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
    powershell -ExecutionPolicy Bypass -File scripts/replay.ps1

linux, macos, git bash :

    bash scripts/demo.sh
    bash scripts/replay.sh

- demo : runs the tests, builds, plays the match, ends with demo: ok
- replay : plays the match twice and compares the sha256, ends with replay: ok

## more

- ARCHITECTURE.md : modules and data flow
- REPRODUCIBILITY.md : every command with its expected output
- agents/README.md, scripts/README.md, fuzz/README.md, tests/interop/README.md
- journal/ : the decisions
