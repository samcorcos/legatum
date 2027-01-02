# Questions to Claude

A Cloudflare Worker that answers the questions a player types to the advisor or in the command bar, with Claude Haiku.
Both are one chat (`app/src/ui/CommandBar.tsx`), called the bar below. The README's Privacy section is the promise to
players.

- The page (`app/src/ui/ask/askClaude.ts`) sends `POST /v1/ask` with `{rules, question, facts}`, only after the player agrees,
  in solo and online games. A fact is one of the bar's own written answers (`app/src/ui/ask/questions.ts`), a line on what
  the player has, the card of a thing the question names, or the last exchanges of the chat (`chat`). All of it is worked out
  from what the player can see, and what they asked while Claude was off is left out. The game's state never leaves the browser.
- What the advisor suggests is not a fact of its own. It is sent only as part of `chat`, when the player types a question
  in a chat that already holds it, with the names players typed for themselves taken out. The player can start that chat
  by asking about the suggestion, and at a big moment the advisor starts it unasked.
- The Worker reads the in-game Guide from the live site (`src/guide.ts`), so a change to the rules needs no deploy here. Each
  question reads the site's `versions.json`, and the Guide again only when a build changes.
- `rules` is the game's rules version (the build-time count from `app/rules-version.mjs`). Every build still kept in
  `versions.json` is answered from its own rules: the newest rules version reads `guide/phone.json` from the live site, and
  earlier kept rules versions read that build's exact `app/public/guide/phone.json` from its `commit` in the public repository
  (cached by commit). Only rules versions no longer listed in `versions.json`, or lacking a matching Guide, get 409 before
  anything is counted or asked, and the bar shows its closest written answer, if one is close.
- The model gets the Guide (`app/public/guide/phone.json`, an old name for the ordinary Guide, without the credits and the history articles), then the facts, then the
  question. The Guide and instructions are the same for everyone, so they are read from the prompt cache.
- Claude can cite only the ids of real facts and Guide sections: the reply's schema lists them. A section's id is made from its
  title, because Claude mixed up numbered ones.
- `check` in `src/model.ts` refuses a reply that names an unknown source or place, holds a number that neither the
  game's facts nor the Guide sections it cites hold, or is not plain text. It matches figures, not meaning, so a true figure can still be used
  wrongly. When a reply fails this check, the page sends the same request once more, if the player's consent and game are
  unchanged. For any error the page says Claude can't answer, then shows its closest written answer if one is close.
- Limits per UTC day: 40 questions for a client address, 200 for a network and `MAX_QUESTIONS_PER_DAY`
  (`wrangler.jsonc`) for everyone together, counted by the `Quota` object from `infra/games/src/quota.ts`. The last one
  bounds the calls to the model, not the credit they use or the hosting: a question that misses the cache reads the whole
  Guide, about 35,000 tokens, and each active rules version has its own prompt cache entry.
- No question or answer is stored or logged. The day's counts are kept against salted hashes of addresses, never the
  addresses; the first question of a later day deletes them.
- Only the website offers this. The desktop app never does (`ASK_URL` in `askClaude.ts`), and the Worker does not
  accept them (`ALLOWED_ORIGINS`), so turning it off never waits for an app update.

## Turn it on

1. Use an Anthropic organization that cannot spend beyond its included credit: no purchased balance, automatic reload
   or invoicing. Make a key for this Worker alone.
2. Optional on Workers Paid: limit what hosting can cost. The maintainer went live without a limit on 28 December 2026, because
   300 questions a day are far below what the plan includes. On the Workers Free plan nothing is billed. To set one, open Billing, then Spend
   Management in the Cloudflare dashboard and set a spending limit for Workers and one for Durable Objects. They count
   only use beyond what the plan includes, and are not exact. Each lasts until the next billing period, or until it is
   raised or removed.
   - The [Workers limit](https://developers.cloudflare.com/workers/platform/spend-management/) stops new calls to every
     Worker on the account: the relay, accounts and game uploads too.
   - The [Durable Objects limit](https://developers.cloudflare.com/durable-objects/platform/spend-management/) stops new
     calls to every Durable Object and their stored data's reads and writes. WebSockets already open keep working, and
     data already stored is still billed.
3. Set the repository variable `LEGATUM_ASK_DEPLOY` to `on` and run **Typed questions** on `master`. Until then nothing
   deploys.
4. `npx wrangler secret put ANTHROPIC_API_KEY`.
5. Run the question set below. All of it must pass.
6. Set the repository variable `LEGATUM_ASK_URL` to `https://ask.playlegatum.com` and run **Deploy web**.

To turn it off at once: `npx wrangler secret delete ANTHROPIC_API_KEY`. That stops every call to Anthropic, and the bar
shows its closest written answer, if one is close. Pages of players who agreed still send their questions to the Worker, which refuses them. To
stop that too, clear `LEGATUM_ASK_URL` and run **Deploy web**. A page already open stops when it reloads. An earlier build
kept for a saved game (`v/<id>/`, 30 days) still has the address, and the Worker keeps refusing it.

## When it can't answer

The Worker names the reason in `error`. The bar has its own words for `today`, `credit`, `busy`, `answer`, `rules` and `off`
(`troubleOf` in `askClaude.ts`), and says “Claude can’t answer right now.” for the others. The closest written answer follows, if
one is close.

| `error` | Meaning |
| --- | --- |
| `today` | the day's questions are used up, for this address, its network or everyone; the bar says in how many hours to ask again |
| `credit` | Anthropic reported a billing problem: no credit, a payment, or a spending limit that may have to reset |
| `key` | Anthropic refused the key, or what the key may do |
| `busy` | Anthropic was rate limited, overloaded, slow or out of reach |
| `answer` | the reply failed `check` |
| `failed` | anything else: a request Anthropic refused, or a reply that was not usable |
| `rules` | the game's rules version is not among the builds the live site serves |
| `guide` | the live site's Guide could not be read, or the site was changing |
| `off` | there is no key |

Once a day `.github/workflows/ask-check.yml` asks the live Worker one question. If no answer comes in three tries, it opens
an issue for the maintainer with the last reason and what to check first, and closes it when Claude answers again. It starts once
`LEGATUM_ASK_URL` is set.

## Check it

```sh
npm ci && npm test && npm run typecheck
ANTHROPIC_API_KEY=... npm run questions   # 32 questions to the real model; spends API credit
```

The question set (`test/questionSet.ts`) passes when every reply survives `check`, each of the seven questions the game
cannot answer gets "I don't know", and at least 29 of the 32 match their pattern. A pattern looks for words: it can't
tell every wrong answer from a right one, or see a hidden thing given away. Read the answers too.
