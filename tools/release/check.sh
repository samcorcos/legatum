#!/usr/bin/env bash
# Full local release check for a playtest worktree (see also tools/ci/local-ci.sh).
# Usage: tools/release/check.sh <worktree> <log> "<label>"   e.g. "Playtest 7a" (run detached: nohup ... & disown)
# Set RELEASE_CHECK_DRY_RUN=1 to exercise every step without running builds or tests.
# Steps: build sim, fmt, clippy, workspace tests, WASM, tsc, vitest, app build, Playwright Chromium.
# Each step logs "== name HH:MM" then "exit N"; the summary prints at the end.
# Independent steps overlap: fmt and clippy run beside the tests, each logging to its own file that is appended to
# $L when joined, so the "== name" / "exit N" pairs stay together. Any failed step fails the check.
# Linux: the macOS IOSurface counter is skipped.
set -uo pipefail
W="${1:?worktree}"; L="${2:?log file}"; export LEGATUM_BUILD_LABEL="${3:?build label, e.g. Playtest 7a}"
cd "$W" || exit 1
# Later steps enter app/, so keep paths to the worktree and the log absolute.
W="$(pwd -P)"
case "$L" in /*) ;; *) L="$W/$L";; esac
renice 15 -p $$ >/dev/null 2>&1 || true
export PATH="$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
: > "$L"
surf() { [ "$(uname -s)" = Darwin ] && ioclasscount IOSurface 2>/dev/null | awk '{print $NF}'; true; }
pw_workers() {
  local cores load free workers
  cores="$(getconf _NPROCESSORS_ONLN 2>/dev/null || sysctl -n hw.ncpu 2>/dev/null || echo 4)"
  if [ "$(uname -s)" = Darwin ]; then
    load="$(sysctl -n vm.loadavg 2>/dev/null | awk '{printf "%d", $2}')"
  else
    load="$(awk '{printf "%d", $1}' /proc/loadavg 2>/dev/null)"
  fi
  [ -n "$load" ] || load=0
  free=$(( (cores - load) / 2 ))
  workers=$(( cores / 3 < free ? cores / 3 : free ))
  [ "$workers" -ge 2 ] || workers=2
  [ "$workers" -le 24 ] || workers=24
  echo "$workers"
}
run_rust_tests() {
  local profile="$1"
  if cargo nextest --version >/dev/null 2>&1; then
    cargo nextest run --workspace --no-fail-fast --cargo-profile "$profile" || return $?
    cargo test --workspace --doc --profile "$profile"
  else
    cargo test --workspace --no-fail-fast --profile "$profile"
  fi
}
step() {
  local name="$1" n rc out="${STEP_LOG:-$L}"
  shift
  n="$(surf)"
  if [ "${n:-0}" -ge "${SURFACE_ABORT:-40000}" ]; then
    echo "== $name ABORTED: $n IOSurfaces (WindowServer aborts near 46k; log out or restart first)" >> "$out"
    echo "exit 99" >> "$out"
    echo "$name" >> "$L.failed"
    exit 99
  fi
  echo "== $name $(date +%H:%M) surfaces $n" >> "$out"
  if [ "${RELEASE_CHECK_DRY_RUN:-0}" = 1 ]; then
    echo "dry run: $*" >> "$out"
    rc=0
  else
    "$@" >> "$out" 2>&1
    rc=$?
  fi
  echo "exit $rc (surfaces $(surf))" >> "$out"
  [ "$rc" -eq 0 ] || echo "$name" >> "$L.failed"
  return 0
}
# bg_step <name> <command...>: run a step in the background with its own log; join_steps appends the logs to $L.
BG_PIDS=""; BG_NAMES=""
bg_step() {
  local name="$1"
  ( STEP_LOG="$L.$name"; : > "$STEP_LOG"; step "$@" ) &
  BG_PIDS="$BG_PIDS $!"; BG_NAMES="$BG_NAMES $name"
}
join_steps() {
  local pid name
  for pid in $BG_PIDS; do wait "$pid"; done
  for name in $BG_NAMES; do cat "$L.$name" >> "$L"; rm -f "$L.$name"; done
  BG_PIDS=""; BG_NAMES=""
}
rm -f "$L.failed"
[ -e app/node_modules ] || ln -s "$(git rev-parse --path-format=absolute --git-common-dir)/../app/node_modules" app/node_modules
step build-sim cargo build -q --release -p legatum-sim

# fmt and clippy use the debug profile directory, the tests the release one, so they overlap without cargo lock waits.
bg_step fmt cargo fmt --all --check
bg_step clippy cargo clippy --workspace --all-targets -- -D warnings
step test run_rust_tests release
join_steps
step wasm scripts/build-wasm.sh
cd app || exit 1
step tsc npx tsc --noEmit
step build npm run build
step vitest npx vitest run --maxWorkers=6 --testTimeout=60000
# WebKit never runs on the macOS host (it crashed WindowServer); Linux CI (.github/workflows/ci.yml) covers Linux browser checks.
step playwright npx playwright test --workers="${LEGATUM_PW_WORKERS:-$(pw_workers)}"
join_steps
grep -E "^== |^exit " "$L" | paste - - | tee -a "$L.summary"
# Every step runs so one check reports everything, but any failed step fails the release check.
FAILED=""; [ ! -f "$L.failed" ] || FAILED="$(tr '\n' ' ' < "$L.failed")"
if [ -n "$FAILED" ]; then echo "RELEASE CHECK FAILED:$FAILED" | tee -a "$L" "$L.summary"; exit 1; fi
echo "RELEASE CHECK PASSED" | tee -a "$L" "$L.summary"
