# Opt-in 3D unit squads (Beta) setting (2027-01-02)

**Decision (maintainer, 2027-01-02, #5322).** Ship multi-figure 3D unit squads behind an opt-in Beta toggle in Settings (`3D unit squads`), **Off by default**, so the maintainer and players can try the look in live games before deciding whether squads should replace single figures as the default.

## Behavior when On

- **Foot combat units:** 4 figures at 0.65× scale in a staggered formation, dropping `4 → 3 → 2 → 1` as health falls below 75%, 50%, and 25%.
- **Scouts:** 3 figures at 0.67× scale with wider spacing so cloaks do not overlap, dropping `3 → 2 → 1` below 67% and 34%.
- **Cavalry:** 3 riders at 0.65× scale in a wedge, dropping `3 → 2 → 1` below 67% and 34%.
- **Single-figure units:** Settler, Heir to the Throne, War Elephant, Chariot, siege and artillery pieces, tanks and vehicles, drones, aircraft, and ships remain 1 figure with the standard ring.
- **Rings and grounding:** Active squads draw a quieter translucent outer ring and tight per-soldier ground contact shadows in the existing ring pass (no extra draw calls).
- **Idle cadence and close-ups:** Visible squads on High quality at zoom `>= 1.0` raise idle refresh from 4 Hz to 20 Hz; Low quality, zoomed-out views, and Off stay at 4 Hz to save battery. Close-up pack thresholds scale with `figure_scale` so smaller squad soldiers do not load close-up meshes early.

## Behavior when Off (default)

Single-figure units, standard rings, 4 Hz idle cadence, and existing tests remain unchanged. The game remembers the player's choice on this device and switches live without reloading the page or moving the camera. The maintainer will decide after playtesting whether to promote squads to the default.
