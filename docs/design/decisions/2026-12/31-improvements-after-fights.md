# 2026-12-31: What a turn builds appears after its last fight (#4467)

**Decision.** While a turn plays back, everything below waits until the last fight you can see is over. Your team's own fights, which play one at a time, count too:
- new and upgraded improvements, roads, buildings, wonders and Walls
- new cities, with the Settler standing there until then
- city growth, a new era's look, new borders and newly revealed resources
- Victory Point seals, and the glint on a promoted or upgraded unit

They then appear in the same order and at the same pace as before.

**What does not wait.**
- A captured or razed city, and its land, changes when it falls.
- Pillaged improvements, cleared camps, explored ruins and treaty seals keep their times.
- Panels, the turn report and orders use the new state at once.

On a turn without a fight nothing changes. When the player skips the fights, what is left of them plays at once and the rest follows it. With map animations off or reduced motion nothing waits.

**Why.** A farm that popped up beside a fight drew the eye away from it, and told the turn in the wrong order: the rules settle fights before cities are founded and production is done. This replaces the line in `16-engagement-queue.md` that said the turn's map effects do not wait for the queue.
