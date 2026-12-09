#!/usr/bin/env bash
# Points Git at the versioned hooks in .githooks.
set -euo pipefail

cd "$(dirname "$0")/.."

git config core.hooksPath .githooks
printf '%s\n' 'Git hooks enabled from .githooks.'
