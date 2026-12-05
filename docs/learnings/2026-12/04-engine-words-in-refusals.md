# Engine words reach players through refusal and report strings

Date: 2026-12-04

A new player could not follow the move-preview warning for ending a move on a friendly unit
("Your Spearman stays on that tile: this unit can't end its move on it and stops beside it"). It
described what the engine does to the unit, never the rule behind it (two military units, or two
civilians, can't share a tile). A sweep of player text found the same pattern elsewhere: core
reasons and report lines written in engine terms ("spawn tile", "outstanding proposal", "at this
boundary", "resolves turn N", "no retaliation", "meeting engagement", "adjacent").

- Core reason strings are player text: `ui/copySource.test.ts` scans them, so a new copy rule in
  `app/src/test/copyRules.ts` covers core and app at once.
- Some app code matches core strings by text (`productionPurchases.ts` `SPAWN_BLOCKER`,
  `format.ts` `cityProductionFailure`'s suffix strip, `offerStatus.ts` `OUTSTANDING`,
  `crates/sim/src/telemetry.rs` line-of-sight counter, `crates/ai/tests/full_game.rs` offer
  reasons). Grep the whole repo for the old text before rewording a core reason.
