# On the 3D table a fight is drawn with solid marks, not ink (2026-12-25)

**Decision (lead, after the final art review).** The 3D map no longer uses the engraved combat marks of the 2D map: ink spikes, rings,
and missiles with a pale outline. Over painted miniatures they looked like a cartoon, which this map must never do
(`24-3d-map-is-a-tabletop.md`). The 2D map draws exactly as before.

**What it draws** (since changed: `27-3d-arrows-and-bolts.md`, and hits and losses in `27-3d-blows-land-with-weight.md`). A hit is a short warm flash, thrown earth (stone chips from a town, water at sea) and low dust. Arrows, balls, shells
and bombs are small shaded things with a soft shadow on the ground. Dark smoke marks a loss, or powder that went off.

**What stays readable.** The marks are small, so the struck piece stays in sight. Several blows on one hex share its smoke. Flashes, earth
and smoke thin out over a town's plate; missiles and aircraft may still cross one. The damage numbers are unchanged.

**What stays the same.** What is played, and when, comes from the one plan (`app/src/map/combatFx.ts`), so the 3D map shows no fight
that the 2D map would not. The marks are in `app/src/map/combatFxTable.ts`.
