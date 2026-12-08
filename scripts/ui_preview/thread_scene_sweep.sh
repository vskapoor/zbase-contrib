#!/usr/bin/env bash
# Runs every thread demo scene headless and prints the state each one reports.
#
#   scripts/ui_preview/thread_scene_sweep.sh [--seconds N] [SCENE...]
#
# Each scene logs one line at debug level,
#   demo.threads.scene_state=route=...;panel=...;threads=...;kept_out=...
# and this script prints it beside the scene's name, or "NO STATE LINE" when the
# scene never reported one (a crash, or a scene that never reached its state).
# Needs a demo build: cargo build --features demo-fixtures. Each run uses a fresh
# ZBASE_DATA_DIR, so real settings are never touched. Exits 1 if any scene gave
# no state line.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
ALL_SCENES=(thread thread-empty threads-view threads-view-empty threads-view-failed
  thread-kept-out thread-panel-slack thread-keyboard)
SECONDS_PER_SCENE=6
SCENES=()
while [[ $# -gt 0 ]]; do
  case "$1" in
    --seconds) SECONDS_PER_SCENE="$2"; shift ;;
    *) SCENES+=("$1") ;;
  esac
  shift
done
[[ ${#SCENES[@]} -gt 0 ]] || SCENES=("${ALL_SCENES[@]}")

TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
BIN="$TARGET_DIR/debug/zbase"
[[ -x "$BIN" ]] || { echo "missing $BIN; build with --features demo-fixtures" >&2; exit 1; }

missing=0
for scene in "${SCENES[@]}"; do
  data_dir="$(mktemp -d "${TMPDIR:-/tmp}/zbase-thread-sweep.XXXXXX")"
  log="$data_dir/run.log"
  env ZBASE_DATA_DIR="$data_dir" ZBASE_BENCH_USE_DEMO=1 ZBASE_BENCH_SKIP_BACKEND=1 \
    ZBASE_DEMO_SCENE="$scene" ZBASE_DEMO_THEME=light ZBASE_LOG_LEVEL=debug \
    "$BIN" >"$log" 2>&1 &
  pid=$!
  sleep "$SECONDS_PER_SCENE"
  kill "$pid" 2>/dev/null || true
  wait "$pid" 2>/dev/null || true
  line="$(grep -o 'demo.threads.scene_state=[^"]*' "$log" | tail -n 1 || true)"
  if [[ -n "$line" ]]; then
    printf '%-22s %s\n' "$scene" "${line#demo.threads.scene_state=}"
  else
    printf '%-22s NO STATE LINE (log kept: %s)\n' "$scene" "$log"
    missing=1
    continue
  fi
  rm -rf "$data_dir"
done
exit "$missing"
