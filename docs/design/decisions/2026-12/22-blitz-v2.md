# 2026-12-22 · Blitz v2 is a 30-turn VP race (#2401)

**Decision (maintainer, 2026-12-21, in chat):** "Build Blitz v2 test". They had said Blitz "is off ... it's not fun" and allowed bending the rules, as long as it "still feel[s] like the same game to the degree that's possible". This is a playtest version: it replaces the first Blitz (`18-blitz-mode.md`) only if it plays well.

**The approved design.**

1. 30 turns on a smaller map (36 by 24). Production costs 40%, growth 50%, research stays at 50%.
2. Start with 1 extra Settler instead of 3. Move a unit into a ruin and it becomes your city.
3. Win on VP, not score: a captured city is worth 1 VP while you hold it, an Age card opens every 10 turns, the first empire to the target wins, and turn 30 goes to the most VP. Score only breaks a tie.

Units, combat, the technology tree and faction rules are unchanged, except faction goals (below).

**Why.** In the first Blitz 40% of turns landed nothing, the 3 free Settlers were the whole expansion phase, and the score paid for sitting still: an empire that attacked won no more often than one that did not (`docs/learnings/2026-12/21-blitz-why-not-fun.md`). A tester beat Hard easily and would not replay it, partly because the game stopped at the last turn.

**Changed while building it.** The maintainer confirmed the first two on 2026-12-22 ("Keep both changes"); the other two are Claude's judgment.

- **The target is 4 VP, not about 6.** In 400 Hard games with a target of 6 nobody reached it: the best empire ended on about 2 VP and never passed 4.
- **Faction goals are off.** Athens and the Celts met theirs in nearly every game and won 72% and 67%, while nine factions met theirs in 2% of games or fewer. With goals off they win 21% and 23%.
- **The AI values an attack more in Blitz** (`plan.rs`, "short game"), because no later game is worth saving the army for.
- **One more turn** is offered after any Blitz game, won, lost or drawn, and is the main button.

**Measured** (200 Hard games, 4 random factions, 25% is an even share): `docs/learnings/2026-12/22-blitz-v2-first-numbers.md`.

**Open.** Egypt wins 50%, Switzerland and Germany 11%. Only 2.5% of AI games end at the target before turn 30, and 42% end tied on VP. The Celts sack most cities they take, so only original capitals score for them. Each needs a human playtest before tuning.
