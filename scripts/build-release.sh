#!/usr/bin/env bash
# Build the Sparrow launcher with the release profile defined in Cargo.toml and
# enforce the binary size budget. Extra arguments are forwarded to cargo.
#
# Usage: scripts/build-release.sh [cargo build args...]
#   SPARROW_SIZE_LIMIT=6000000  (bytes, exclusive; default 6,000,000)
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

LIMIT="${SPARROW_SIZE_LIMIT:-6000000}"

case "$(uname -s)" in
  MINGW*|MSYS*|CYGWIN*) BIN="target/release/sparrow-launcher.exe" ;;
  *)                    BIN="target/release/sparrow-launcher" ;;
esac

echo "==> cargo build --release $*"
start_ms=$(date +%s%3N)
cargo build --release "$@"
end_ms=$(date +%s%3N)
build_ms=$((end_ms - start_ms))

# Check both possible locations in case CARGO_TARGET_DIR is redirected.
if [[ -n "${CARGO_TARGET_DIR:-}" && -f "$CARGO_TARGET_DIR/release/${BIN#target/release/}" ]]; then
  BIN="$CARGO_TARGET_DIR/release/${BIN#target/release/}"
fi

if [[ ! -f "$BIN" ]]; then
  echo "ERROR: release binary not found at $BIN" >&2
  exit 1
fi

SIZE=$(stat -c %s "$BIN" 2>/dev/null || stat -f %z "$BIN")
HUMAN=$(awk -v s="$SIZE" 'BEGIN { printf "%.2f MiB", s / 1048576 }')

printf '\n==> built in %.1fs\n' "$(awk -v ms="$build_ms" 'BEGIN { print ms / 1000 }')"
printf '==> %s\n' "$BIN"
printf '==> size: %s bytes (%s), limit: %s bytes\n' "$SIZE" "$HUMAN" "$LIMIT"

if (( SIZE >= LIMIT )); then
  echo "FAIL: release binary is at or above the size limit" >&2
  exit 1
fi

echo "OK: release binary is under the size limit"
