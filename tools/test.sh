#!/usr/bin/env bash
# Runs the engine-free core's unit tests (no Horizon SDK needed).
set -euo pipefail
cd "$(dirname "$0")/.."
cargo test --manifest-path core-tests/Cargo.toml "$@"
