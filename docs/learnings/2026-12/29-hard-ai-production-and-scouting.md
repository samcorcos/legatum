# Hard AI: retiring two low-leverage experiments (mission-closed production and Scout ruin stops)

- **Date:** 2026-12-29
- **Tracking:** Campaign [#3894](https://github.com/samcorcos/legatum/issues/3894) ([retirement note](https://github.com/samcorcos/legatum/issues/3894#issuecomment-8191495451)), [#3918](https://github.com/samcorcos/legatum/issues/3918), closed draft PR [#3920](https://github.com/samcorcos/legatum/pull/3920), [#4055](https://github.com/samcorcos/legatum/issues/4055)
- **Scope:** Historical diagnostic records only. No code changes, no new simulations, and no gameplay or strength claims.

Two Hard AI follow-ups under [#3894](https://github.com/samcorcos/legatum/issues/3894) were retired without shipping code after independent design reviews returned **Don't do this**. Both lessons guard against building complex fixes or skewed screens around small effects.

---

## 1. Mission-closed production legality (#3918, closed draft #3920)

**Sources:** Design amendment ([#3918#issuecomment-8179415896](https://github.com/samcorcos/legatum/issues/3918#issuecomment-8179415896)), independent Claude Mode C review ([#3918#issuecomment-8180826609](https://github.com/samcorcos/legatum/issues/3918#issuecomment-8180826609)), and closed unmerged draft PR [#3920](https://github.com/samcorcos/legatum/pull/3920).

### What the historical audits showed

Two same-state Hard audits on **historical rules 186** replayed the **same 96 discovery seeds** (`1531001–1531096`, six distinct random peoples from the full roster, Live Hard in every seat) in two modes. Because both modes share the same 96 seeds, they are **not** 192 independent games and must not be pooled as independent samples.

| Outcome (rules 186, same 96 seeds) | Missions + Industry | Missions only |
| --- | ---: | ---: |
| Audited Hard decisions | 133,203 | 129,184 |
| Decisions with a refused order (`SetProduction`) | 7 | 4 |
| City ends the turn with the same production either way | 3 | 1 |
| City already building something gets a different build | 2 | 1 |
| **Idle city gains a legal build** | **2** | **2** |

Across both modes (`262,387` decisions), there were **`11` decisions with refused orders** and only **`4` idle city-turns gained a legal build** (`1531011` T201, `1531081` T164 with Industry; `1531047` T285, `1531066` T202 without). A refused order leaves any ongoing build running, an idle city still banks up to `60` Production (`IDLE_PRODUCTION_CAP`), and Hard can choose again next turn.

### Why checking legality during selection failed

- **Side effects on unrelated legal orders:** Draft [#3920](https://github.com/samcorcos/legatum/pull/3920) failed the agreed legality-only identity test in both modes. In Missions + Industry (`1531093` T234, Mongols), stopping a mission in city 12 led the candidate to order a Settler there, which via `plan_cities`'s shared tally switched **city 25** from a legal Settler to Munitions Works. In missions-only (`1531083` T222, Athens), it added a `Spearman` order in Sounion when Athens lost Sounion at resolution and neither arm had a production refusal or dropped build.
- **Exempting active builds does not close the cause:** The narrower refusal-only amendment ([#3918#issuecomment-8179415896](https://github.com/samcorcos/legatum/issues/3918#issuecomment-8179415896)) would still have kept about ten selection checks, and the independent review ([#3918#issuecomment-8180826609](https://github.com/samcorcos/legatum/issues/3918#issuecomment-8180826609)) identified three structural gaps:
  1. Filtering during selection (`goal_chain` / `mission_wish`) acts before knowing whether an order would be refused (promoting the next wish can let `mission_buys` spend shared Gold when a closed world wonder would have been skipped, or change a batch when a city with `<= 3` turns left would not have ordered the wonder).
  2. A legal replacement in one city still updates `plan_cities`'s shared tally and can still alter another city's choice (the Mongols `1531093` T234 ordering effect).
  3. Exempting active builds does not fit purchases, since buying a closed item is a new order even while the city is building it.

  The amendment was never built or tested. The review expected it to fix both known failures. Gaps 1 and 3 came from reading the code and did not appear in the audits, so a clean rerun on these seeds would not show they were closed.
- **Outgrew a small bug fix:** The draft reached ~100 added lines of non-test Rust and 1,006 lines of tests, crossing the stop conditions in the initial review and adopted scope.

### Why we stopped and when to revisit

- **Why stop:** The refusal is real but nearly free, the fix outgrew a small patch, and checking legality during selection cannot guarantee that unrelated legal orders elsewhere stay unchanged. No strength or gameplay claim is made.
- **Evidence required to revisit:** A rules or AI change that makes mission-closed refusals common, a case where a refusal costs a city several turns, or the same error reaching a player's own orders — paired with a design that proves structurally that only the city with the refused order can change, and any future AI benchmark following [#3919](https://github.com/samcorcos/legatum/issues/3919) (`players=6`, `random_all_factions=true`, six distinct full-roster draws, never pinned).

---

## 2. Scout adjacent-ruin diversion test (#4055, #3894)

**Sources:** Observational study and one-turn diversion proposal ([#3894#issuecomment-8183972498](https://github.com/samcorcos/legatum/issues/3894#issuecomment-8183972498)) and retirement decision ([#4055](https://github.com/samcorcos/legatum/issues/4055), [closing note](https://github.com/samcorcos/legatum/issues/4055#issuecomment-8191466273)).

### What the historical observational study showed

On **historical rules 188** (96 capped public games on unchanged simulator `c0ad28ef1`, Standard 48×32, missions/deals/Industry on, Colonies off, six distinct random peoples from the full roster, Live Hard in all six seats, seeds `1531001–1531096`; opportunities counted on turns 1–40 and games observed through turn 64; predating the rules 191 scoring change), there were **`478` first adjacent-ruin opportunities** across 95 of 96 games and 333 of 576 seats:

- **`311` prompt friendly pickups:** `147` collected that turn by the qualifying Scout, `50` by another friendly unit that turn, and `114` by the same side over the next five turns.
- **`167` (`34.94%`) uncollected by the friendly side through five turns:** `62` collected later by a friendly unit, `67` by another owner (including possible allies), `34` still unclaimed at turn 64, and `4` ending at elimination at or after the deadline — leaving `105` with no recorded friendly pickup before observation ended (at most `0.18` per seat).
- **Pass-throughs already collect:** Under the rules, the first unit to enter a ruin explores it, so **all `75` observed Scout pass-throughs collected their ruins**. That does not mean routes elsewhere usually collect: `417` orders named another destination (and one skipped), with `88` leading to a same-Scout pickup that turn (including those `75` pass-throughs). Of `60` orders directly targeting a ruin, `59` collected immediately and the last led to a friendly pickup within five turns.

### Why we stopped and when to revisit

- **Why stop:**
  - **No forced stops:** Stopping a Scout on an adjacent ruin tests a shorter move, not a route continuing through the ruin, and risks shortening exploration or displacing other pickups.
  - **One-sided selection rule:** The proposed threshold (`48` of `478`, or `0.083` immediate pickups per seat) counted gains only in the `167` cases known afterwards to be delayed. Harm to the `311` prompt pickups would have been reported but did not count against continuing. A live planner cannot tell the two groups apart in advance.
  - No diversion test or gameplay change was run. Opportunity counts alone do not measure Science, VP, development timing, or win probability.
- **Evidence required to revisit:** Current-rules evidence (with any AI benchmark following [#3919](https://github.com/samcorcos/legatum/issues/3919): `players=6`, `random_all_factions=true`, six distinct full-roster draws, never pinned) showing substantially more missed ruin opportunities or a measurable link between early ruin income and earlier settlements, Libraries, or mission progress — paired with a route-choice design that distinguishes passing through a ruin from stopping on it and measures both gains and harms across all affected moves (including prompt pickups).
