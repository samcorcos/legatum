#!/usr/bin/env bash
# Run the same checks as .github/workflows/ci.yml on this machine (a Claude cloud container, the user's Mac or the
# build box), one after another, and print a Markdown summary to paste into the PR as the CI record.
#
#   tools/ci/local-ci.sh [--base origin/master] [--summary FILE]
#
# Used while GitHub Actions is unavailable (2026-11-21: the private repo's Actions limit). Every step runs even if an
# earlier one fails, so one run shows every failure. In a Claude cloud container set LEGATUM_WASM_NO_OPT=1: its proxy
# blocks the binaryen download wasm-pack needs for wasm-opt. On Linux, install mesa-vulkan-drivers first, or the 3D map
# step fails. Exit status is non-zero if any step failed.
set -uo pipefail
cd "$(dirname "$0")/../.."

base="origin/master"
summary=""
while [ $# -gt 0 ]; do
  case "$1" in
    --base) base="$2"; shift 2 ;;
    --summary) summary="$2"; shift 2 ;;
    *) echo "unknown argument: $1" >&2; exit 2 ;;
  esac
done
[ -n "$summary" ] || summary="$(mktemp -t local-ci-XXXX.md)"

rows=()
failed=0
step() {
  local name="$1"; shift
  local start=$SECONDS
  echo "::: $name"
  if "$@"; then
    rows+=("| $name | pass | $(( (SECONDS - start) / 60 ))m$(( (SECONDS - start) % 60 ))s |")
  else
    rows+=("| $name | **FAIL** | $(( (SECONDS - start) / 60 ))m$(( (SECONDS - start) % 60 ))s |")
    failed=1
  fi
}

rust_group() {
  # shellcheck disable=SC2046
  if cargo nextest --version >/dev/null 2>&1; then
    cargo nextest run --cargo-profile ci-test $(python3 tools/ci/rust_test_groups.py args "$1") --no-fail-fast
  else
    cargo test --profile ci-test --no-fail-fast $(python3 tools/ci/rust_test_groups.py args "$1")
  fi
}

step "Gate & script regression tests" bash -c "python3 -m unittest discover -s tools/gates -p 'test_*.py' && python3 -m unittest discover -s scripts -p 'test_*.py'"
step "Gates (check.py --checks-only)" python3 tools/gates/check.py HEAD --base "$base" --checks-only --skip art
step "Test groups cover every target" python3 tools/ci/rust_test_groups.py check
step "App test shards cover every test file" node tools/ci/app_test_shard.mjs check 5
step "Rust format" cargo fmt --all --check
step "Rust lint (clippy --all-targets)" cargo clippy --workspace --all-targets -- -D warnings
step "Rust lint (3D map)" cargo clippy -p legatum-render --all-targets --features landscape -- -D warnings
step "Doctests" cargo test --workspace --doc
for g in $(python3 tools/ci/rust_test_groups.py names | tr -d '[]",'); do
  step "Rust tests: $g" rust_group "$g"
done
step "3D map Rust tests" tools/ci/render_3d_tests.sh
if ! command -v wasm-pack >/dev/null 2>&1; then
  # Same version as CI; a fresh cloud container has none (about a minute to build).
  step "Install wasm-pack 0.15.0" cargo install wasm-pack --version 0.15.0 --locked
fi
step "WASM build (ci profile)" env LEGATUM_CI_PROFILE=1 LEGATUM_WASM_NO_OPT=1 scripts/build-wasm.sh
step "3D map build (ci profile)" env LEGATUM_CI_PROFILE=1 LEGATUM_WASM_NO_OPT=1 scripts/build-map-web.sh
step "App dependencies" bash -c 'cd app && npm ci'
if [ -z "${PLAYWRIGHT_BROWSERS_PATH:-}" ] && [ ! -d /opt/pw-browsers ]; then
  step "Chromium for art render tests" bash -c 'cd app && npx playwright install chromium'
fi
step "App tests" bash -c 'cd app && CI=true npm test'
step "App build" bash -c 'cd app && npm run build'
step "App build references" node tools/release/check-dist-refs.mjs app/dist
step "Relay dependencies" bash -c 'cd infra/relay && npm ci'
step "Browser smoke tests (site build)" env LEGATUM_RELAY_URL=http://127.0.0.1:8787 LEGATUM_WEB_MAP=1 scripts/build-web.sh --skip-wasm
step "Browser smoke tests" bash -c 'cd app && npx playwright test --workers=4 --trace off --reporter=list e2e/game.spec.ts e2e/exit-to-title.spec.ts e2e/turn-flow.spec.ts e2e/contrast.spec.ts'
step "3D map tests" bash -c 'cd app && LEGATUM_WEB_MAP=1 LEGATUM_HOSTED_WORKERS=2 npm run e2e:hosted -- mapSurface --trace off'
deploy_tests() { # The tests that can stop a deploy, on a site built with stand-ins for the live site's addresses (as in ci.yml).
  export LEGATUM_GAMES_URL=https://games.example LEGATUM_ACCOUNTS_URL=https://accounts.example
  export LEGATUM_ASK_URL=https://ask.example LEGATUM_FEEDBACK_URL=https://feedback.example
  LEGATUM_RELAY_URL=http://127.0.0.1:8787 LEGATUM_WEB_MAP=1 scripts/build-web.sh --skip-wasm &&
    (cd app && npx playwright test --workers=4 --trace off --reporter=list -c e2e-hosted/playwright.config.ts 'e2e-hosted/(?!mapSurface)')
}
step "Browser tests that can stop a deploy" deploy_tests

{
  echo "### Local CI: $(git rev-parse --short HEAD) on $(uname -sm), $(getconf _NPROCESSORS_ONLN 2>/dev/null || echo '?') cores"
  echo
  echo "The same checks as \`.github/workflows/ci.yml\`, run by \`tools/ci/local-ci.sh\` while GitHub Actions is unavailable."
  [ "${LEGATUM_WASM_NO_OPT:-0}" != 1 ] || echo "WASM built without wasm-opt (LEGATUM_WASM_NO_OPT=1: this host cannot download binaryen); wasm-opt only shrinks the file."
  echo
  echo "| Step | Result | Time |"
  echo "| --- | --- | --- |"
  printf '%s\n' "${rows[@]}"
  echo
  if [ "$failed" = 0 ]; then echo "**Result: all checks passed.**"; else echo "**Result: FAILED.**"; fi
} > "$summary"
echo
cat "$summary"
exit "$failed"
