#!/usr/bin/env bash
# Tests for the Stop and PreToolUse hooks: they never block on learnings, remind once per change set, and exit 0
# silently when jq or shasum is missing. Run: bash .claude/hooks/test-hooks.sh
set -u
here="$(cd "$(dirname "$0")" && pwd)"
fail=0
check() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: got [$2] want [$3]"; fail=1; fi; }

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
repo="$tmp/repo"
mkdir -p "$repo/docs/learnings" "$repo/.claude/hooks" "$repo/src"
git -C "$repo" init -q
git -C "$repo" -c user.email=t@example.invalid -c user.name=t commit -q --allow-empty -m init
echo "# digest" > "$repo/docs/learnings.md"

run_learn() { printf '{}' | CLAUDE_PROJECT_DIR="$repo" PATH="$1" bash "$here/learnings-check.sh"; echo "exit=$?"; }

out=$(run_learn "$PATH")
check "first run records state and stays quiet" "$out" "exit=0"
echo "fn main() {}" > "$repo/src/a.rs"
out=$(run_learn "$PATH")
case "$out" in *systemMessage*Reminder*exit=0) r=reminder ;; *) r="$out" ;; esac
check "code change gives one reminder, exit 0" "$r" "reminder"
case "$out" in *'"decision"'*) b=blocked ;; *) b=no ;; esac
check "never blocks" "$b" "no"
out=$(run_learn "$PATH")
check "same change set stays quiet" "$out" "exit=0"
echo "fn main() { 1; }" > "$repo/src/a.rs"
echo "## 2026-11-22: x" > "$repo/docs/learnings/2026-11.md"
out=$(run_learn "$PATH")
check "a learnings archive edit counts" "$out" "exit=0"

# A PATH with git, bash and coreutils but no shasum, sha256sum or jq.
bin="$tmp/bin"
mkdir -p "$bin"
for t in bash git cat cut sed grep find sort mktemp env dirname printf; do
  p=$(command -v "$t" 2>/dev/null) && ln -s "$p" "$bin/$t"
done
echo "fn main() { 2; }" > "$repo/src/a.rs"
out=$(run_learn "$bin")
check "no hash tool: silent exit 0" "$out" "exit=0"

out=$(printf '{"tool_input":{"command":"pkill -f vitest"}}' | PATH="$bin" bash "$here/no-pkill.sh"; echo "exit=$?")
check "no-pkill without jq: allows, exit 0" "$out" "exit=0"
if command -v jq >/dev/null 2>&1; then
  out=$(printf '{"tool_input":{"command":"pkill -f vitest"}}' | bash "$here/no-pkill.sh")
  case "$out" in *deny*) d=deny ;; *) d="$out" ;; esac
  check "no-pkill with jq: denies pkill -f" "$d" "deny"
fi

out=$(printf '{"transcript_path":"/nonexistent"}' | CLAUDE_PROJECT_DIR="$repo" PATH="$bin" bash "$here/docs-check.sh"; echo "exit=$?")
check "docs-check without jq: silent exit 0" "$out" "exit=0"

# With as many documents as the repository has, both hooks finish well within their 30-second limit
# and still notice a change. One process per document took over 30 s (issue 4997).
if command -v jq >/dev/null 2>&1 && command -v python3 >/dev/null 2>&1; then
  mkdir -p "$repo/docs/learnings/many" "$repo/docs/playtests" "$repo/docs/design/decisions" "$repo/.claude/skills"
  for i in $(seq 1500); do echo "$i" > "$repo/docs/learnings/many/a $i.md"; done
  touch "$repo/CLAUDE.md" "$repo/docs/playtests/human-reasoning.md"
  memory="$tmp/home/.claude/projects/$(cd "$repo" && pwd | sed 's#[/.]#-#g')/memory"
  mkdir -p "$memory"
  ask() { printf '{"type":"user","uuid":"%s","message":{"content":"from now on use blue"}}\n' "$1" > "$tmp/talk.jsonl"; }
  run_docs() { printf '{"transcript_path":"%s"}' "$tmp/talk.jsonl" | HOME="$tmp/home" CLAUDE_PROJECT_DIR="$repo" bash "$here/docs-check.sh"; echo "exit=$?"; }
  blocked() { case "$1" in *'"decision": "block"'*exit=0) echo yes ;; exit=0) echo no ;; *) echo "$1" ;; esac; }

  start=$SECONDS
  run_learn "$PATH" > /dev/null
  echo changed > "$repo/docs/learnings/many/a 700.md"
  echo "fn main() { 3; }" > "$repo/src/a.rs"
  check "many documents: a changed learning counts" "$(run_learn "$PATH")" "exit=0"
  echo "fn main() { 4; }" > "$repo/src/a.rs"
  case "$(run_learn "$PATH")" in *Reminder*) r=reminder ;; *) r=none ;; esac
  check "many documents: code alone gives the reminder" "$r" "reminder"
  ask one
  check "many documents: an unrecorded decision blocks once" "$(blocked "$(run_docs)")" "yes"
  check "many documents: the same message does not block again" "$(blocked "$(run_docs)")" "no"
  ask two
  echo changed > "$repo/docs/learnings/many/a 800.md"
  check "many documents: a recorded decision does not block" "$(blocked "$(run_docs)")" "no"

  # Without xargs there is no digest: stay quiet and leave the saved state alone.
  for t in bash git cat cut sed grep find sort env dirname printf tr jq python3 shasum sha256sum; do
    mkdir -p "$tmp/no-xargs"
    p=$(command -v "$t" 2>/dev/null) && ln -sf "$p" "$tmp/no-xargs/$t"
  done
  state() { cat "$repo/.claude/hooks/.last-learnings-check" "$repo/.claude/hooks/.last-docs-check"; }
  before=$(state)
  echo "fn main() { 5; }" > "$repo/src/a.rs"
  check "learnings-check without xargs: silent exit 0" "$(run_learn "$tmp/no-xargs" 2>&1)" "exit=0"
  ask three
  check "docs-check without xargs: silent exit 0" "$(PATH="$tmp/no-xargs" run_docs 2>&1)" "exit=0"
  check "without xargs: the saved state is unchanged" "$(state)" "$before"
  [ $((SECONDS - start)) -lt 20 ] && q=quick || q="$((SECONDS - start)) s"
  check "many documents: the hook runs take under 20 s" "$q" "quick"
fi

# Tests for pr-merged-check.sh
out=$(printf '{}' | CLAUDE_PROJECT_DIR="$repo" PATH="$bin" bash "$here/pr-merged-check.sh"; echo "exit=$?")
check "pr-merged-check without gh/jq: silent exit 0" "$out" "exit=0"

if command -v jq >/dev/null 2>&1; then
  gh_bin="$tmp/gh_bin"
  mkdir -p "$gh_bin"
  cat > "$gh_bin/gh" <<'GHEOF'
#!/usr/bin/env bash
printf '%s\n' "${FAKE_GH_JSON:-}"
GHEOF
  chmod +x "$gh_bin/gh"

  # On default branch (master/main): silent exit 0 even if FAKE_GH_JSON is OPEN
  git -C "$repo" checkout -q -B master
  out=$(printf '{}' | FAKE_GH_JSON='{"number":99,"state":"OPEN","url":"https://example.invalid/99","labels":[]}' \
    CLAUDE_PROJECT_DIR="$repo" PATH="$gh_bin:$PATH" bash "$here/pr-merged-check.sh"; echo "exit=$?")
  check "pr-merged-check on master: silent exit 0" "$out" "exit=0"

  # On feature branch: OPEN PR with needs-review -> factual reminder, exit 0, never blocks or commands a timer
  git -C "$repo" checkout -q -B gemini/test-pr
  out=$(printf '{}' | FAKE_GH_JSON='{"number":99,"state":"OPEN","url":"https://example.invalid/99","labels":[{"name":"needs-review"}]}' \
    CLAUDE_PROJECT_DIR="$repo" PATH="$gh_bin:$PATH" bash "$here/pr-merged-check.sh"; echo "exit=$?")
  case "$out" in *systemMessage*PR\ \#99*gemini/test-pr*still\ OPEN*not\ merged*exit=0) r=reminder ;; *) r="$out" ;; esac
  check "pr-merged-check on OPEN PR: emits factual reminder, exit 0" "$r" "reminder"
  case "$out" in *schedule\ a\ 15-minute*) t=commanded ;; *) t=informational ;; esac
  check "pr-merged-check stays informational (does not unconditionally command timer)" "$t" "informational"
  case "$out" in *'"decision"'*) b=blocked ;; *) b=no ;; esac
  check "pr-merged-check never blocks" "$b" "no"

  # OPEN PR with needs-human -> silent exit 0
  out=$(printf '{}' | FAKE_GH_JSON='{"number":99,"state":"OPEN","url":"https://example.invalid/99","labels":[{"name":"needs-human"}]}' \
    CLAUDE_PROJECT_DIR="$repo" PATH="$gh_bin:$PATH" bash "$here/pr-merged-check.sh"; echo "exit=$?")
  check "pr-merged-check on needs-human PR: silent exit 0" "$out" "exit=0"

  # OPEN PR with status:handoff -> silent exit 0
  out=$(printf '{}' | FAKE_GH_JSON='{"number":99,"state":"OPEN","url":"https://example.invalid/99","labels":[{"name":"status:handoff"}]}' \
    CLAUDE_PROJECT_DIR="$repo" PATH="$gh_bin:$PATH" bash "$here/pr-merged-check.sh"; echo "exit=$?")
  check "pr-merged-check on status:handoff PR: silent exit 0" "$out" "exit=0"

  # MERGED PR -> silent exit 0
  out=$(printf '{}' | FAKE_GH_JSON='{"number":99,"state":"MERGED","url":"https://example.invalid/99","labels":[]}' \
    CLAUDE_PROJECT_DIR="$repo" PATH="$gh_bin:$PATH" bash "$here/pr-merged-check.sh"; echo "exit=$?")
  check "pr-merged-check on MERGED PR: silent exit 0" "$out" "exit=0"
fi

exit $fail
