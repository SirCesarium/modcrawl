#!/usr/bin/env bash
# Runs the CI checks plus local guards for the feature matrix and rustdoc.
# Keep the CI portion in sync with .github/workflows.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo fmt --all -- --check
cargo clippy --all-features --all-targets -- -D warnings
cargo test --all-features
cargo test --no-default-features --lib
cargo test --no-default-features --features classfile --lib
cargo clippy --no-default-features --lib -- -D warnings
cargo clippy --no-default-features --features classfile --lib -- -D warnings
RUSTDOCFLAGS="-D warnings" cargo doc --all-features --no-deps --locked
cargo check --all-features --locked
cargo check --target wasm32-unknown-unknown --no-default-features --features classfile,wasm --locked

if command -v bun >/dev/null 2>&1; then
  (
    cd web
    bun install --frozen-lockfile
    bun run lint
    bun run check
    bun run test
    bun run build
  )
else
  printf '%s\n' 'bun not found, skipping web checks'
fi
