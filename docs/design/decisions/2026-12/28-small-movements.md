# Small movements make the world feel alive (2026-12-28)

**Decision (maintainer):** quiet, constant movement is part of how Legatum should feel, and we add it consistently. The maintainer said of
the surf on the 3D map's beaches: "it's subtle but it makes things feel so good". The surf is the standard to compare new movement with.

**Why.** The map should feel like a living world to explore, not a board with pieces on it. Movement nobody has to look at does that
without asking the player for anything.

## What earns its place

1. **It is something that would move there anyway:** water, wind, a fire, an animal, a machine at work.
2. **You can find it at normal zoom in the real game, but it never calls you.** Units, name plates, warnings and sieges stay
   stronger. If you must compare two pictures to see it, drop it. Don't make it larger than the towns' scale to get it noticed: the town
   pennants are the only exception (`28-3d-pennants-are-larger-than-life.md`).
3. **It never says something false.** Smoke means damage, so nothing peaceful smokes. Land the player only remembers stands still, and so
   does a pillaged work: movement must not reveal what the player can't see.
4. **It is slow, and each thing keeps its own time.** Neighbours never move in step. Things that share a cause share it: woods, crops
   and pennants take the same wind.
5. **It never makes the player wait.** Decoration never delays an order or holds back a true number.
6. **It can be turned off and costs little.** Map animations Off and reduced motion stop it. It uses the map's slow shared clock and asks
   for no frames while it is out of view or too small to see.

For how much a standing figure moves, start from the strength the maintainer chose for three foot units
(`27-3d-standing-clip-strength.md`), then tune each figure at normal zoom.

## How to add one

1. Look at one picture of the place at zoom 1.25 first. What lies behind the movement decides whether it can be seen.
2. Put a rough version in the real game, on real saves, at 1000x600 and 1440x900. Ask whether someone who isn't looking for it would
   notice it, and what else it could be taken for.
3. Drop it if either answer is bad, and write down why. Finish it only after that.
4. Judge it from a film, not a still, and measure its cost.

How the 3D map's clock and frame requests work is in `plans/tabletop.md` ("Standing movement on the 3D map").

## Tried and dropped

Don't try these again without a new idea: chimney smoke (`27-3d-no-chimney-smoke.md`), birds (`28-3d-no-birds.md`), cloud shadows
(`28-3d-no-cloud-shadows.md`), snow blowing off peaks (`docs/learnings/2026-12/28-3d-snow-off-a-peak-looks-like-smoke.md`), and
ridden horses that graze (`31-3d-horses-do-not-graze.md`).

**When to stop.** More movement is not better. Once the things that would really move do, another one competes with the units. Add one
only when something on the map looks wrong for standing still.

Issue: #3845.
