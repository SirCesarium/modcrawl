#!/usr/bin/env bash
# Time the scanning commands against a directory of JARs.
#
# Usage: scripts/bench.sh [JAR_DIR]
#
# Defaults to `.smoke_fixtures`; run
# `scripts/fetch_modrinth_fixtures.sh --include-heavy` first to populate it.
# The commands print JSON so parsing, not rendering, dominates the measurement.

set -euo pipefail

cd "$(dirname "$0")/.."

JAR_DIR="${1:-.smoke_fixtures}"
BIN="${MODCRAWL_BIN:-target/release/modcrawl}"

if [ ! -d "$JAR_DIR" ]; then
  printf 'error: %s does not exist; run scripts/fetch_modrinth_fixtures.sh\n' "$JAR_DIR" >&2
  exit 1
fi

cargo build --release --quiet

count=$(find "$JAR_DIR" -type f -name '*.jar' | wc -l)
printf '%s JAR(s) in %s\n\n' "$count" "$JAR_DIR"

run() {
  local label="$1"
  shift

  local start end elapsed
  start=$(date +%s%N)
  "$BIN" "$@" --json > /dev/null
  end=$(date +%s%N)

  elapsed=$(( (end - start) / 1000000 ))
  printf '%-22s %6d ms\n' "$label" "$elapsed"
}

run classes classes "$JAR_DIR"
run metadata metadata "$JAR_DIR"
run loader loader "$JAR_DIR"
run dep dep "$JAR_DIR"
run side side "$JAR_DIR"
run mixins mixins "$JAR_DIR"
run "mixins --overlaps" mixins "$JAR_DIR" --overlaps
run "mixins --conflicts" mixins "$JAR_DIR" --conflicts
run dupes dupes "$JAR_DIR"
run grep grep net/minecraft "$JAR_DIR"
