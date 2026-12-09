#!/usr/bin/env bash
# Runs the same checks as CI. Keep in sync with .github/workflows.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo fmt --all -- --check
cargo clippy --all-features --all-targets -- -D warnings
cargo test --all-features
cargo check --all-features --locked
cargo check --target wasm32-unknown-unknown --no-default-features --features classfile,wasm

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
