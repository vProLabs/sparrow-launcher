#!/usr/bin/env bash
# Time warm builds without cleaning anything. Never deletes target artifacts.
#
# Usage:
#   scripts/bench-build.sh            # warm check + warm debug build
#   scripts/bench-build.sh --release  # additionally time a warm release rebuild
#
# The release timing touches src/main.rs first (mtime only, no content change)
# so Cargo actually rebuilds the local crate instead of reporting "Finished" in
# 0.05s. Dependency crates stay cached and are NOT recompiled.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

WITH_RELEASE=0
for arg in "$@"; do
  case "$arg" in
    --release) WITH_RELEASE=1 ;;
    -h|--help) sed -n '2,12p' "$0"; exit 0 ;;
    *) echo "unknown argument: $arg" >&2; exit 2 ;;
  esac
done

TARGET_DIR="${CARGO_TARGET_DIR:-target}"
TMP_LOG="$(mktemp)"

ms() { date +%s%3N; }

run_timed() {
  local label="$1"
  shift
  local start end status
  : > "$TMP_LOG"
  start=$(ms)
  set +e
  "$@" 2>&1 | tee "$TMP_LOG"
  status=${PIPESTATUS[0]}
  set -e
  end=$(ms)
  if (( status != 0 )); then
    printf '\n!! %s FAILED after %d ms (exit %d)\n' "$label" "$((end - start))" "$status" >&2
    return "$status"
  fi
  printf '\n==> %s: %d ms (%.2f s)\n' "$label" "$((end - start))" \
    "$(awk -v ms="$((end - start))" 'BEGIN { print ms / 1000 }')"
  if grep -q '^   Compiling windui ' "$TMP_LOG"; then
    printf '==> windui: RECOMPILED\n'
  elif grep -q '^   Compiling ' "$TMP_LOG"; then
    printf '==> windui: cached (other crates recompiled: %s)\n' \
      "$(grep -c '^   Compiling ' "$TMP_LOG")"
  else
    printf '==> windui: cached, nothing recompiled\n'
  fi
}

echo "==> target dir: $TARGET_DIR"
echo "==> $(cargo --version), $(rustc --version)"
echo

run_timed "warm cargo check --all-targets" cargo check --all-targets
run_timed "warm cargo build (debug)" cargo build

if (( WITH_RELEASE )); then
  echo
  echo "==> touching src/main.rs to force a local rebuild (content unchanged)"
  touch src/main.rs
  run_timed "warm cargo build --release" cargo build --release
fi

BIN="target/release/sparrow-launcher"
if [[ -f "$TARGET_DIR/release/sparrow-launcher" ]]; then
  BIN="$TARGET_DIR/release/sparrow-launcher"
fi
if [[ -f "$BIN" ]]; then
  printf '\n==> %s: %s bytes\n' "$BIN" "$(stat -c %s "$BIN")"
fi
