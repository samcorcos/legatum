# 3D units need a new method, and 3D work uses spare capacity

**Date:** 2027-01-01

**Decisions (maintainer)**

1. **3D units are not good enough, and improve too slowly.** "Right now they're not very good. And the rate of improvement is very slow." Beside Humankind 2 and Civilization VII, "ours look like a cheap knockoff by comparison." He asked for a new strategy, if there is one. He has not chosen a method.
2. **3D is polish.** "3D gets whatever resources are available in excess. But it's definitely not the blocking constraint right now." How large its share is after the pause gets decided later.
3. **Playing a large new system before release is not a requirement.** If it delays each release by hours, "then no": releases "start stacking up on each other", and playtesting is sometimes the fastest way to find out. He left it to our judgment where it creates no new constraint.

**New method for units (lead; one trial, no rollout yet)**

- No new figures are shaped by code while this is tested. In November, three attempts to sculpt a premium Spearman by script in Blender [fell short](../../../learnings/2026-11/25-3d-unit-premium-look-source-models.md). On 28 December we returned to [figures made from numbers](../../../learnings/2026-12/28-3d-people-from-numbers.md). Grips, movement and file sizes improved, but not enough.
- Each earlier trial improved one part and left the others weak. The next one puts all of them on one foot soldier: a good sculpt, captured or animator-made movement, fine surface detail with real metal and leather, and cloth that moves.
- This retests two earlier choices, on this one figure only: [no material sheet per figure](../2026-12/31-no-material-sheet-per-figure.md), which was tried on a code-shaped body, and [stiff cloth](../2026-12/24-3d-units-are-painted-miniatures.md). Both stand for every other unit until the maintainer has seen the film.
- It compares an AI-made body with a professional sculpt under an open licence. Bought models may not sit in a public repository.
- The maintainer sees a film of it in the game beside today's Spearman before any other unit is touched. It stops after two rounds if it is not plainly better in motion.

**Large new systems (lead):** an agent may play one through before or alongside its release if that adds no delay. Drop this if the first trial finds nothing useful.
