# A second line for nine one-line technology cards (rules 113)

2026-12-06. The benchmarks below used the pre-embarkation Rules 106 branch. The second lines ship with Rules 107.

After the split (rules 104) twelve cards still showed a single row. Nine now carry one small
second line, each reusing a rule the game already has: Horsemanship (Pastures +1 Production),
Code of Laws (1 more city free of upkeep), Education (a further 5% off a technology another
empire knows), Banking (Gold purchases 10% cheaper), Ballistics (1 more XP per shot at a unit),
Replaceable Parts (+5 heal outside own territory), Flight (cities see 1 tile farther),
Electricity (+1 Science per University family), Mass Mobilisation (+10 heal in own territory).
Rocketry, Armoured Warfare and Composite Armour stay single-unit cards: one strong unit is
enough of a headline.

- One commit per line, in a chain, lets each be measured alone with `ai-bench.yml`: candidate =
  commit i, baseline = commit i-1, the same search string on both arms. Nine runs of 1,408 paired
  games (all factions, 8 players, plain Hard) took about an hour of wall time on hosted runners.
  The workflow does not write `docs/sim-results`; the tables are in the pull request.
- No line moved the tracked seat's win rate at p < 0.05. The largest were Horsemanship (16.7% to
  14.8%, McNemar p = 0.09) and Code of Laws (16.6% to 18.2%, p = 0.15). Per-faction moves at 128
  games each stayed within about 8 points either way, which is the noise at that size (one
  standard error is about 4 points).
- The tracked seat's baseline win rate itself ran from 15.3% to 18.9% across the nine seed
  sets, far more than any one line moved it. Compare arms within a run, never across runs.
- Dispatch pitfalls: an empty `baseline_search` or `candidate_search` sent by the REST dispatch
  falls back to the workflow defaults, which differ between the arms (k=0 against k=2), so the
  run measures search, not the change. Pass the same explicit string to both. The candidate
  commit must be on the remote before the dispatch.
- Horsemanship now gives the Aztecs something (Pastures), so `data::skipped_techs` no longer
  lists it for them; the skip list is derived, so only the pinned test and the docs moved.
- Rules that read a constant directly (`CITY_SIGHT`, `HEAL_FIELD`, `BUY_COST_PERCENT`,
  `CITY_UPKEEP_FREE`) had copies outside the rule: the wonder-discovery check, a visibility
  equivalence test, the AI's rest value, three AI price estimates. The first three now go
  through the per-empire function; the AI price estimates still assume 200% (noted in
  `docs/status/state-of-the-ai.md`).
- Code of Laws is a Classical technology everyone researches, so from the mid-game the free
  city count is 6 again for nearly every empire (rules 87 had nudged it from 6 to 5; 5 now
  applies only before Code of Laws). The upkeep lever was first measured at 6 free
  (`docs/learnings/2026-11/26-city-upkeep-catch-up.md`: Rome won 20 of 32 from turn 80 with 6
  free, against 32 of 32 with no upkeep), so that evidence covers the state after Code of Laws.
  It was not re-run here: the recorded positions are not in the repository.
- A second line needs a painting (`unlockArt.test.ts` requires one per effect row). Seven borrow
  an existing painting that shows the rule and is not the card's own unit or building. A
  building's painting means that building, so Walls for city sight and a Granary for healing
  were rejected in art review: Flight's and Mass Mobilisation's rows are listed as owed and draw
  their icon. Dedicated paintings are owed for those two first, then Ballistics, Replaceable
  Parts, Education and Banking.
