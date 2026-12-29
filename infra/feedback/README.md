# Send feedback

A Cloudflare Worker that posts what a player writes in the game as a public issue on this repository. The README's
Privacy section is the promise to players.

- The page (`app/src/sendFeedback.ts`) sends `POST /v1/feedback` with `{text, details}`; the answer is `{number}`, the
  issue's number. The form shows every detail before anything is sent.
- Issues are opened by the GitHub App **Legatum Player Feedback**, never the maintainer's account: agents trust the
  maintainer's words. The app is installed on this repository only and may read and write issues, nothing else.
- The text is a stranger's. `src/issue.ts` removes hidden characters and puts it in a code block that it cannot close, so
  nothing in it is a mention, link, image or HTML. A detail in any other form than expected refuses the whole request.
- Limits per UTC day: 10 for a client address and `MAX_FEEDBACK_PER_DAY` (`wrangler.jsonc`) for everyone together, counted
  by the `Quota` object from `infra/games/src/quota.ts` against salted hashes of addresses.
- The Worker keeps no feedback text or raw addresses and writes no request logs. `Quota` stores a salt, the day's counts by
  hashed address and network, and the day's total. The next submission on a later UTC day deletes the old counts.
- The error `failed` means no issue was opened. `unsure` means GitHub did not answer clearly, so one may have been: the
  game then asks the player to check before posting again.

The issues are read each night by the [feedback triage](../../docs/ops/loops/feedback-triage.md).

## Turn it on

1. Merge to `master`: `.github/workflows/feedback.yml` deploys the Worker. Without its key it refuses everything.
2. Set the key. GitHub's file is PKCS#1 and the Worker needs PKCS#8:
   `openssl pkcs8 -topk8 -nocrypt -in KEY.pem | npx wrangler secret put GITHUB_APP_KEY`
3. Set the repository variable `LEGATUM_FEEDBACK_URL` to `https://feedback.playlegatum.com` and run **Deploy web**.

To turn it off at once: `npx wrangler secret delete GITHUB_APP_KEY`. To take the button away, clear
`LEGATUM_FEEDBACK_URL` and run **Deploy web**.

## Check it

```sh
npm ci && npm test && npm run typecheck
```
