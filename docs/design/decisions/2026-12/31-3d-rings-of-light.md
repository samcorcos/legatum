# Units on the 3D map stand on the land in a ring of light (2026-12-31)

**Decision (user).** Units on the 3D map lose the round stone base. He asked for "more of an augmented reality circle around each of
the units", and said why: "The color is still useful to be able to quickly tell units apart on which one is which faction, but having
a marble base makes it feel too much like I'm just playing a board game and not enough I'm building a whole world here." He saw
pictures before and after, and approved the second version (issue #4521).

**What it means (lead).**

- **The figure stands on the land itself**, or on the deck of a bridge. A boat lies in the water, and the foam follows its hull.
- **A ring on the ground says whose it is.** One line in the owner's colour, a thin pale line inside it, a dark outer edge and a soft
  glow. It is as wide as the stone was, or a little wider round the machines that were made larger (`31-3d-machine-sizes.md`), so
  that a hull never hides the colour. The pale line and the dark edge keep it readable on sand, snow, farmland and water. Brown on
  sand is the quietest.
- **It is light, not a thing.** It follows the slopes, casts no shadow and takes none. It fades as its unit falls. It is never thinner
  than the screen can show, so it holds when zoomed out.
- **A resting aircraft hovers over its ring** at the height its rod held it, where its flights begin and end. The rod is gone.
- **The shadow of a unit that falls pales as it does, only sooner.** It used to sink into the ground, which only looked right while a stone hid it.
- **The packs keep their stones.** The renderer leaves the stone and the rod out as it loads a pack (`rings.rs`), so every height in a
  pack and in the art scripts still counts from the foot of the stone.

**What stays.** The badge over each unit still says what it is, whose, and how hurt. The 2D map does not change.

It follows from `31-the-3d-map-is-a-real-place.md`.

**Replaces in part** `24-3d-units-are-painted-miniatures.md` and `24-3d-map-is-a-tabletop.md` (the stone base with the owner's rim), and
the lines in `27-3d-towns-stand-in-the-land.md` and `27-3d-fog-of-war.md` that say units keep their stones.
