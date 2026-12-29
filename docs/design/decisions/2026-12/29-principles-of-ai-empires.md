# Principles of AI Empires

**Date:** 2026-12-29

**Decision:** Adopt the five timeless principles, the Swap Test, and the two collision rules in [`docs/design/principles-of-ai-empires.md`](../../principles-of-ai-empires.md) as Legatum's enduring philosophy for computer-controlled empires.

- **Named AI Empires:** Distinguishes computer-controlled seats from human opponents in multiplayer, matches the game's title screen and Guide wording, and covers AI teammates as well as rivals. Only the maintainer modifies `principles-of-ai-empires.md`.
- **Asymmetric difficulty rule (Principle 2):** Harder difficulties must never cheat (no extra yields, fog peeking, or rule exemptions — build the strongest AI purely through better decisions). By contrast, easier difficulties *may* use deliberate nerfs or handicaps (such as Easy's existing dropped-order handicap in `crates/ai/src/difficulty.rs`) if players find the AI too tough.
- **Sharp scope:** Trimmed from an earlier seven-principle draft by removing generic "bots should play well" items and keeping only genuine design commitments that still hold in a 1v1 duel (leaving multilateral behavior to [`principles-of-diplomacy.md`](../../principles-of-diplomacy.md)).

**Why:** Playing against AI empires should prepare players for skilled human opponents — without hiding broken rules behind weak AI or propping up Hard with artificial buffs.

**Issue/PR:** `#4094`
