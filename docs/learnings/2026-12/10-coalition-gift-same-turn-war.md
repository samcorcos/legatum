# Coalition Gold gift to a team declared on the same turn

**Date:** 2026-12-10 · **Issue:** #1454

A surprise declaration (from Peace) resolves before gifts in `resolve_turn` (`declare_surprise_wars`, then `gifts::apply_gifts`), and it draws the target's allies in at once; other declarations take effect at the turn boundary, so a gift that turn still reaches a team about to be an enemy. A Hard AI that declared War on a team and gave that team (or its ally) coalition Gold on the same turn got `Gold gift not given: you are at War with ...`, and `plan_coalition_gift` had already taken the amount out of `gold_left`, so the Gold sat unused for the rest of the turn.

Fix: `diplomacy.rs` passes the teams declared on this turn (already in `self.orders` or in this pass's `decisions`) to `plan_coalition_gift`, which skips those teams and their allies. A planner that reads only the turn-start view must also check the orders it has already queued when one order changes the legality of another.
