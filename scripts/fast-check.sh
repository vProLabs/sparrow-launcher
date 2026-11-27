#!/usr/bin/env bash
# Fast local verification: type-check every target and run Clippy with the
# same denial level as CI. Does not produce a binary and does not clean.
#
# Usage: scripts/fast-check.sh [extra cargo check args...]
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

echo "==> cargo check --all-targets $*"
cargo check --all-targets "$@"

echo "==> cargo clippy --all-targets -- -D warnings"
cargo clippy --all-targets -- -D warnings
