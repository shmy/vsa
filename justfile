dev:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTC_WRAPPER=sccache
    cargo watch -q -c -x "run --package server" -w src -w features -w infrastructure

check:
    #!/usr/bin/env bash
    set -euo pipefail
    export RUSTC_WRAPPER=sccache
    cargo watch -q -c -x "check --workspace" -w src -w features -w infrastructure

build:
    cargo build --package server --release --locked
    ls -lh target/release

build_linux_x86_64_gnu:
    cargo build --package server --release --target x86_64-unknown-linux-gnu --locked
    ls -lh target/x86_64-unknown-linux-gnu/release

pre_commit:
    cargo machete
    cargo sort features/**
    cargo sort
    cargo fmt --all
    cargo clippy --workspace