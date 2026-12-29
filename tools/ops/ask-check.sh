#!/usr/bin/env bash
# One question to the live Worker (infra/ask). Opens an issue when no answer comes, and closes it when one does.
# Needs ASK_URL, GH_TOKEN and RUN (this run's link). Called by .github/workflows/ask-check.yml.
set -euo pipefail
title="Claude has stopped answering typed questions"
mark="<!-- ask-check -->"
for try in 1 2 3; do
  rm -f reply.json
  # The rules of the site as it is now, read again for each try: a deploy changes them, and master may be ahead of the
  # site. Unreadable, it still asks, so that the Worker's reason is reported.
  rules=$(curl -sSf -m 30 --retry 2 "${SITE:-https://playlegatum.com}/versions.json" | jq -e '.builds[0].rules') || rules=0
  body=$(jq -nc --argjson rules "$rules" '{rules: $rules, question: "how do I heal my units?", facts: [{id: "heal", question: "How do I heal my units?", text: "Leave the unit alone. A unit that does not move or fight heals each turn.", can_show: false}]}')
  code=$(curl -sS -m 30 -o reply.json -w '%{http_code}' -H 'Origin: https://playlegatum.com' -H 'Content-Type: application/json' -d "$body" "${ASK_URL%/}/v1/ask") || code=000
  # Only fixed words leave the reply: it goes into a public issue.
  if [ "$code" = 200 ] && jq -e '.answer | type == "string"' reply.json >/dev/null 2>&1; then why=; break; fi
  why=$(jq -r '.error // "no answer"' reply.json 2>/dev/null | grep -xE 'credit|key|busy|failed|answer|guide|rules|off|today|no answer' || echo 'no reply')
  [ "$try" = 3 ] || sleep "${ASK_CHECK_WAIT:-60}"
done
# Only this workflow's own issue: a person may file one with the same title.
open=$(gh api -X GET 'repos/{owner}/{repo}/issues' -f state=open -f creator='github-actions[bot]' -f per_page=100 \
  --jq "[.[] | select(.title == \"$title\" and (.body // \"\" | contains(\"$mark\")))][0].number // empty")
if [ -z "$why" ]; then
  echo "Claude answered."
  [ -z "$open" ] || gh issue close "$open" --comment "Claude is answering again: $RUN"
  exit 0
fi
case $why in
  credit) fix="Anthropic reported a billing problem or a spending limit. Check credit, payment and limits under Billing in the Claude Console. A reached limit may last until it resets." ;;
  key) fix="Anthropic refused the key or what it may do. Check in the Claude Console that the key is active and its workspace may use the model, before making a new one." ;;
  off) fix="The Worker has no key. If that was not on purpose, set it with \`npx wrangler secret put ANTHROPIC_API_KEY\` in \`infra/ask\`." ;;
  today) fix="The Worker counted too many questions today: from this runner's address, from its network or from everyone. Players may still get answers. Try a question on the site first." ;;
  rules) fix="The Worker and the site named different rules. If this repeats, compare the site's \`versions.json\` with \`SITE\` in \`infra/ask/src/guide.ts\`." ;;
  guide) fix="The Worker could not read the Guide or \`versions.json\` from the live site (\`infra/ask/src/guide.ts\`). Check that both open in a browser." ;;
  busy) fix="Anthropic was rate limited, overloaded or out of reach. Look into it if this repeats." ;;
  failed) fix="Anthropic refused the request or gave no usable reply. Check that the model in \`infra/ask/src/model.ts\` is still offered." ;;
  answer) fix="Claude's answer failed the Worker's check. Run the question set in \`infra/ask\` if this repeats." ;;
  *) fix="The Worker gave no usable reply. Check that it is deployed, and Cloudflare's spending limits." ;;
esac
echo "::error::$why (HTTP $code)"
[ -n "$open" ] || gh issue create --title "$title" --assignee samcorcos --label needs-human --body "@samcorcos the daily check asked three times and got no answer. The last try said **$why** (HTTP $code). $fix

A player who gets no answer is told so, and sees the written answer if there is one. This issue closes itself when Claude answers again. [Run]($RUN)

Written by the Typed questions check workflow.
$mark"
exit 1
