#!/usr/bin/env bash
# Stop hook: a one-line reminder, never a block. When stopping on a non-master branch
# whose GitHub PR is still OPEN (and not labeled needs-human or status:handoff), remind
# interactive and /goal sessions that a task is not done until the PR is merged into master
# (user, 2026-12-07). Silent exit 0 on any missing tool (git, gh, jq) or network/auth error.
trap 'exit 0' ERR
set -uo pipefail

input=$(cat 2>/dev/null || true)
case "$input" in *'"stop_hook_active":true'*|*'"stop_hook_active": true'*) exit 0 ;; esac

cd "${CLAUDE_PROJECT_DIR:-$(pwd)}" 2>/dev/null || exit 0
command -v git >/dev/null 2>&1 || exit 0
command -v gh >/dev/null 2>&1 || exit 0
command -v jq >/dev/null 2>&1 || exit 0
git rev-parse --git-dir >/dev/null 2>&1 || exit 0

branch=$(git branch --show-current 2>/dev/null || true)
case "$branch" in ""|master|main) exit 0 ;; esac

pr_json=$(gh pr view "$branch" --json number,state,url,labels 2>/dev/null || true)
[ -n "$pr_json" ] || exit 0

state=$(printf '%s' "$pr_json" | jq -r '.state // empty' 2>/dev/null || true)
[ "$state" = "OPEN" ] || exit 0

skip=$(printf '%s' "$pr_json" | jq -r '[.labels[]?.name] | any(. == "needs-human" or . == "status:handoff")' 2>/dev/null || true)
[ "$skip" = "true" ] && exit 0

num=$(printf '%s' "$pr_json" | jq -r '.number // empty' 2>/dev/null || true)
url=$(printf '%s' "$pr_json" | jq -r '.url // empty' 2>/dev/null || true)
[ -n "$num" ] || exit 0

msg="Reminder: PR #${num}${url:+ (${url})} is still OPEN, not merged. Tasks and /goal threads are not done until merged into master — do not declare completion yet; schedule a 15-minute native check-in timer to address design/peer feedback (skip for autonomous hourly heartbeats)."
jq -nc --arg msg "$msg" '{systemMessage: $msg}'
exit 0
