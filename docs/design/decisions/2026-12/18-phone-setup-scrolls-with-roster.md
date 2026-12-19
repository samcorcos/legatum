# 2026-12-18 · Phone New game scrolls, and peoples are picked from a roster (#2234)

**Decision (maintainer, 2026-12-18):** the phone New game screen introduced in #2094 was a regression: "much harder to understand what's going on and what you're picking from." The maintainer took the design review's recommended defaults on #2234:

1. **One scrolling screen (option B), not a two-step wizard.** Start game sits in a sticky dock. Every option shows its meaning before it is tapped: AI level as rows with a line each, Game and Map as two-line segments.
2. **Opponents are a count and one summary row.** Picking specific peoples per seat and Teams move to an Opponents page of labelled rows.
3. **Map shows empire counts, not tile dimensions.**
4. **Peoples are picked from a roster grid** (portrait, name, three-word identity) that opens a people card. This replaces the swipe-only pager.

**Why:** the "fits 390×664 with no scroll" goal hid each option's meaning until it was tapped, and left five unlabelled `?` circles for opponents. Pillar 9 (every choice says what it is) and pillar 5 (no meaning that appears only after a tap) outrank fitting one viewport. Players in Polytopia never wonder what they're choosing or how the factions differ, because the whole roster is visible at once.

**Replaces:** phone spec section 14's "one screen, no scroll", "a row of medallions" and "a pager … a portrait strip is the index". The full review is on #2234.
