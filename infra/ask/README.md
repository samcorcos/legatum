# Questions to Claude

A Cloudflare Worker that answers the questions a player types in the command bar, with Claude Haiku. The README's
Privacy section is the promise to players.

- The page (`app/src/ui/ask/askClaude.ts`) sends `POST /v1/ask` with `{question, facts}`, only after the player agrees
  and only in a single-player game. A fact is one of the bar's own written answers (`app/src/ui/ask/questions.ts`),
  worked out from what the player can see. The game's state never leaves the browser.
- The model gets the in-game Guide (`app/public/guide/phone.json`, without the credits), then the facts, then the
  question. The Guide and instructions are the same for everyone, so they are read from the prompt cache.
- `check` in `src/index.ts` refuses a reply that names an unknown source or place, holds a number its sources do not,
  or is not plain text. For any error the page shows its written answer.
- Limits per UTC day: 40 questions for a client address, 200 for a network and `MAX_QUESTIONS_PER_DAY`
  (`wrangler.jsonc`) for everyone together, counted by the `Quota` object from `infra/games/src/quota.ts`. The last one
  bounds the cost: a question that misses the cache reads the whole Guide, about 35,000 tokens.
- Nothing is stored or logged: no question, answer or address.

## Turn it on

1. Use an Anthropic organization that cannot spend beyond its included credit: no purchased balance, automatic reload
   or invoicing. Make a key for this Worker alone.
2. After the first deploy from `master` (`.github/workflows/ask.yml`): `npx wrangler secret put ANTHROPIC_API_KEY`.
3. Run the question set below. All of it must pass.
4. Set the repository variable `LEGATUM_ASK_URL` to `https://ask.playlegatum.com` and run **Deploy web**.

To turn it off at once: `npx wrangler secret delete ANTHROPIC_API_KEY`. The bar goes back to its written answers.

## Check it

```sh
npm ci && npm test && npm run typecheck
ANTHROPIC_API_KEY=... npm run questions   # 30 questions to the real model; costs a few cents at most
```

The question set (`test/questions.ts`) passes when every reply survives `check`, no reply mentions something the facts
say is hidden, every question the game cannot answer gets "I don't know", and at least 27 of the 30 are right.
