# Copyright (C), 2026 Quartz Systems. Some rights reserved. This work is
# licensed under the terms of the MIT license which can be found in the
# root directory of this project.

set shell := ["bash", "-euo", "pipefail", "-c"]

# List recipes.
default:
    @just --list

# Everything CI checks. Must pass before every commit.
[parallel]
check: fmt-check clippy deny test check-headers check-version shellcheck

# Format all Rust code.
fmt:
    cargo fmt --all

fmt-check:
    cargo fmt --all -- --check

clippy:
    cargo clippy --workspace --all-targets --locked -- -D warnings

deny:
    cargo deny check

# cargo-nextest runs every test binary at once, then cargo the doc tests,
# which nextest does not run.
test:
    cargo nextest run --workspace --locked --no-tests=pass
    cargo test --workspace --locked --doc

# Run the compositor with a virtual output and software rendering.
headless *args:
    cargo run -p compositor -- --backend headless {{args}}

# Run the compositor in a window on the current desktop.
nested *args:
    cargo run -p compositor -- --backend winit {{args}}

check-headers:
    ci/headers.sh

check-version:
    ci/version.sh check

shellcheck:
    shellcheck ci/*.sh ci/hooks/*
