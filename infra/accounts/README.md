# Legatum accounts & cloud saves

A Cloudflare Worker (`infra/accounts`) that provides optional passwordless email sign-in and cross-device cloud save sync for Legatum.

- **Sign-in:** `POST /v1/auth/request-code` emails a 6-digit one-time code via [Resend](https://resend.com); `POST /v1/auth/verify-code` exchanges it for a revocable 90-day bearer session token (only the SHA-256 hash is stored in D1).
- The **advisor in new games** starts on for every account. Sign-in and `GET /v1/account` return `account.advisorEnabled`. Settings sends `{"advisorEnabled": false}` or `{"advisorEnabled": true}` to `PUT /v1/account/preferences` with the session token. The Worker stores the choice on the signed-in account and returns the saved boolean in the same format. Choices for individual games and lesson history stay on the device.
- **Cloud saves:** Signed-in clients automatically upload their latest autosave (`PUT /v1/saves/<campaignId>`) after each turn. Saves are stored gzipped in a private R2 bucket (`legatum-saves`) with metadata in D1, capped at 10 campaigns per account (oldest pruned automatically).
- **Deleted saves stay deleted:** `DELETE /v1/saves/<campaignId>` leaves a marker (account, campaign, time). For 90 days, an upload of that game that names a base revision is refused with `409` and `reason: "deleted"`, so a device that had synced it cannot bring it back with its next turn. An upload with no base revision syncs the game again. Expired markers are removed at the next save delete. Saves the server prunes leave no marker.
- **Account deletion:** `DELETE /v1/account` deletes the account, all sessions, all cloud-save rows and deleted-save markers, and every R2 save object for that account.
- **Privacy separation:** Accounts are never joined to anonymous game uploads (`infra/games`) or online relay rooms (`infra/relay`). Request observability logs are disabled (`observability.enabled = false`), and OTP rate limiting uses only salted hashes in a Durable Object.

## Live game feedback

Sign-in and `GET /v1/account` return `account.liveFeedbackAllowed`. It defaults to false. Only approved players see the option to dictate notes, and each player still chooses whether to turn it on. Player preferences cannot change this permission.

After the player signs up, use the private D1 console for `legatum-accounts`. Replace the example with the exact sign-in email, trimmed and lowercased. Keep player addresses out of code, issues and pull requests.

```sql
UPDATE accounts SET live_feedback_allowed = 1 WHERE email = 'player@example.invalid';
```

Check that exactly one row changed. If no row matched, confirm the address and that the player has signed up. To revoke access, use the same statement with `0`. Deleting the account also removes the grant. Signing up again with the same address creates a new account without access.

An open game does not poll for changes. A grant or revocation takes effect at the next successful account check, including on sign-in, page reload, game start or resume. Builds without an accounts service hide the option.

## Local development & tests

Needs Node 22.19 or later.

```sh
cd infra/accounts
npm ci
npm run typecheck
npm test
```

To run the Worker locally with dev code echo (no Resend API key needed):

```sh
echo "DEV_ECHO_CODE=1" > .dev.vars
npx wrangler d1 migrations apply legatum-accounts --local
npm run dev
```

## Deploy

```sh
export CLOUDFLARE_API_TOKEN=...      # Workers Scripts: Edit, D1: Edit, Workers R2 Storage: Edit
npx wrangler d1 create legatum-accounts
# Put the returned database_id into infra/accounts/wrangler.jsonc
npx wrangler d1 migrations apply legatum-accounts --remote
npx wrangler r2 bucket create legatum-saves
npx wrangler secret put RESEND_API_KEY
npx wrangler deploy
```

To update a live Worker, apply new migrations first (`npx wrangler d1 migrations apply legatum-accounts --remote`), then run `npx wrangler deploy`. All signed-in requests need the columns from `0003_advisor.sql` and `0004_live_feedback.sql`. For the first release, grant Live game feedback to the maintainer's account alone after deploying the Worker and before releasing the web change.

Then set the `LEGATUM_ACCOUNTS_URL` repository variable (`https://accounts.playlegatum.com`) so `.github/workflows/deploy-web.yml` passes it into `scripts/build-web.sh`. Without `LEGATUM_ACCOUNTS_URL`, the web build hides the account UI and makes no requests to this Worker.
