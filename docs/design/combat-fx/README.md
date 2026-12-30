# Combat animations

The user (2026-10-24): "it would be nice to see arrows fly and hit someone, city walls hit a unit, units move to a space so i can see things happen... work backwards from what animations would make for an awesome short clip in our promo video."

A resolved turn is now played back on the map in the order the rules resolved it. First comes the ranged phase: every shot, staggered about 190 ms apart, with the city walls answering. Then come the movement rounds, with each melee clash on the step where it happened. Losses and captures follow. Everything is built from the viewer's own events, so nothing hidden is shown, and the effects use the atlas's engraved lines and painted washes.

## The signature effects (what the trailer's war beat needs)

| Effect | How it looks | By era |
| --- | --- | --- |
| Volleys | A fan of ink-stroke missiles with fletching and a fading trail, arcing high and landing across the hex. Shafts stand in the ground a moment. | Arrows (Archer, Composite Archer, Keshig), crossbow bolts (flatter, heavier), musket shot (a streak and a bank of smoke), cannonballs (a dark ball with a vellum halo, a trail and a ground shadow), shells (a smoke trail and a soot column on impact), drones (a small engraved quadcopter). A siege crew throws stones or shot at a city. |
| The walls answer | A walled city fires from the wall that faces its target. | Arrows (Ancient and Classical), bolts (Medieval), cannon (Renaissance), shells (Industrial on). |
| Clash | The attacker lunges, or charges with its own step if it takes the tile. At contact: a vellum flash, a woodcut sunburst with one to three red wedges if blood was drawn, soft dust and thrown debris, and the defender flinches. | Riders kick up a dust trail on the charge. From the Renaissance on, muskets and rifles fire as the lines close. |
| Field Cannon on the 3D map | A small iron ball flies low and meets the visible defender or the facing wall. A unit hit throws dust, snow or spray and four small fragments back toward the gun. A wall hit throws up a large cloud of stone dust and rubble. A miss lands beside the piece. | [Flight and timing](../decisions/2026-12/30-field-cannon-contact.md) |
| Bombardment | Heavy shot hits with a flash, a sunburst, an ink shock ring, soft dust and debris. Bars drain as the blow lands (about 0.4 s) instead of jumping. | |
| A unit destroyed | It stands until the killing blow lands, then topples about its feet, sinks and fades, with dust where it falls and a soot plume. | |
| The capture | When the taker's unit arrives: ink shock rings (the taker's colour inside) and dust off the walls. The capture celebration's gilt sunburst now waits for this moment. | |
| A city under siege | It smoulders for the whole turn. Below 65% health, ember-lit flames appear at the foot of the smoke. At 0 health, shaded stones spill from the wall and a third column rises. | |
| Air strike | An engraved aircraft silhouette crosses high over the target, its shadow sliding below, and drops its bombs. | Bomber and Fighter (Modern on). |
| Air strike met in the air | Drawn as an air fight, never a melee: the striker flies in, the defending Fighter climbs from its city (or a city's Air Defence fires from the ground), they trade machine-gun bursts, and the loser falls trailing smoke, short of the target on open ground (a crash, not a bomb's blast); a striker that lives turns back, its strike not landed, and a Fighter that lives flies home to its city. A plate beside the fight, above both aircraft, takes the first of a few spots clear of their flight, of the cities' banners and meters and of the damage figures, or else the one that hides least, and keeps it; zoomed out it may stand under the meeting or beside it. It reads "Intercepted" ("Dogfight" when two Fighters meet), then opens to a second line for what came of it: "Your Jet Bomber shot down" (red: your loss), "Fighter shot down" (green: theirs), "Both aircraft shot down" or "The strike did not land". The map cue ("Intercepted" or "Shot down") sits where they met and stands in for the plate with map animations off, and the report says the loss once, in the interception line. Sounds: engines, machine guns, a blast where one lands (`docs/design/sound-sources.md`). | Fighter or Air Defence against any strike (`combatFx.ts` `FxIntercept`). |

Every damage cue ("−31", "Destroyed") waits for its own blow, so cues appear in sequence, not all at once. A living unit's figure goes with the unit. A city's sits above its banner and meters, or below its seal zoomed out. A unit's figure, or "Destroyed" over a fallen unit's tile, goes below instead where a city's banner fills the space above (`cueSpot`). Figures that would cover one another step apart; the city's keeps its place. One that would step up into a city's banner goes below its unit or tile instead. One below that meets a banner there goes under the banner or past its side, whichever is nearer. All of the turn's figures are laid out together, shown or not, so none jumps when its neighbour appears or fades (`spreadCues`, issue 2428).

## Art rules (legatum-art)

- Ink, vellum and earth tones; the one accent red only where a blow lands. No glow, no blur, no neon particles.
- Smoke and dust use mottled washes with feathered edges. Smoke is grey-blue, soot is charcoal, and dust is ochre. The renderer caches these puffs, the siege flame tongues and the breach fragments as small canvas sprites.
- Missiles carry a vellum halo, so they read over dark forest.
- Zoomed out (the far tier), only arcs, dots and rings are drawn.

## Setting and accessibility

Settings (title screen and game menu) has **Map animations: On or Off** (user, 2026-10-24: On/Off only, no speed choice; a saved Fast reads as On). Off is the map without animations: every change is instant, units stand where they ended, and the damage numbers still show. Under the system's reduced-motion setting the choice shows Off and cannot be changed. The playback never blocks input or the next turn. If a new turn resolves, its playback replaces the old one.

## Clips and stills

- `combat-fx-v2.mp4`: 16.6 s, 1080p60, frame-stepped from real saves, five real turns. Lugano (8.9.6, T190): the Swiss cannon volley, the Mongol arquebus answer, a kill, the cavalry riding up, Lugano smouldering at 0 HP. Aarau (8.9.2): crossbow bolts, a musket answer, a unit toppling, the capture. Lugano's capture (T200). Shells at Geneva (8.9.4). A bomber pass over Osaka (8.9.5).
- `stills/`: single frames from those turns.
- Rebuild: `app/e2e/media/combat-fx.media.ts` (see its header), on the cloud box, with copies of the saves in `app/e2e/media/fx-saves/` (never the designer's own files).

## Pacing (user, 2026-10-24)

A unit's steps in consecutive rounds run as one smooth glide, eased only at its ends with an even pace in the middle. A multi-hex charge is one charge, and units still meet where the rules had them meet. A unit that waits a round starts a new glide. A step lasts 280 ms, and all the moves fit in at most 1.4 s.

These are the 2D map's times. The 3D map moves at 500 ms a hex, never under 400 ms, so that steps match the ground covered (`docs/design/decisions/2026-12/30-3d-units-move-at-their-animations-pace.md`). There a lost unit falls, lies until 0.7 s after its death, and has faded by 1.05 s (`docs/design/decisions/2026-12/30-3d-the-fallen-lie-and-fade.md`).

Measured on busy real turns, with the human seat moved to the empire with the biggest army in contact (copies of 8.9.2 T221, 8.9.4 T234, 8.9.5 T172 and 8.9.6 T185: up to 13 movers, 5 clashes and 3 deaths): the playback lasts 3.1 to 3.9 s, with the last action at 1.3 to 2.3 s. The target is 4 to 6 s. Before and after clips: `~/LegatumRuns/combat-fx/before4/` and `after3/` (`battle185.mp4`, `battle172.mp4`).

`app/src/map/combatFxPacing.test.ts` holds three deterministic synthetic budgets (total / last action): a quiet one-shot turn is **1.574 / 0.974 s** (limit 2.5 s); a typical war turn with 6 shots, 4 clashes, 6 movers over 4 rounds and 2 deaths is **4.274 / 2.997 s** (limit 4.5 s); a huge turn with 30 shots, 20 clashes, 25 movers over 6 rounds, 8 deaths and 2 captures is **5.878 / 4.078 s** (limit 6.0 s). Short volleys retain 150–300 ms gaps. Large volleys use an even gap, shrinking toward 60 ms; for 30 shots the 60 ms legibility floor spreads launches over 1.74 s, beyond the 1.1 s target span. Flights normally last at least their kind's nominal duration. On the 3D map a Field Cannon's flight can be as short as half that time. Its impact time stays the same. Movement fits within 1.4 s, and the final effect gets a 500 ms tail (at least 600 ms after the volley marker on a shot-only turn).

## Frame cost

Measured on the cloud box. It draws without a GPU, so compare on with off rather than reading absolutes. `perf` and `perf-off` in the media spec, at 1440x810, 4/3 device scale.

| Case | Map draw per frame (mean / max) | Of which effects |
| --- | --- | --- |
| Turn 190 playback, animations off | 1.42 / 3.6 ms | 0 |
| Turn 190 playback, animations on | 1.49 / 3.3 ms | under 0.1 ms |
| Stress: 80 shots, 20 clashes, 20 deaths on screen at once | 2.70 / 6.3 ms | 1.35 / 4.8 ms |

## Code

`app/src/map/combatFx.ts` builds the plan and the per-frame unit state, as pure functions of time; its header says how to add an effect. `combatFxDraw.ts` holds the drawing and shared effect blocks such as `puff`, `rays`, `flash`, and `ring`. The preference lives in `feel/combatFxPreferences.ts` and the control in `ui/CombatFxSettings.tsx`. The tests are `combatFx.test.ts` (unit tests) and `e2e/tour/combat-fx.spec.ts` (the tour, frame-stepped). The optional 3D map plays the same plan with solid marks of its own, in `combatFxTable.ts`. In 3D a hand weapon glints at its measured tip or at the near edge of the defender if it falls short or passes the defender’s centre. Spears, pikes, lances and bayonets leave a brief straight mark along the shaft. Dust and clods fly from the struck side of the defender’s base. When two units share a hex, both the hit and the dirt use the defender’s position at contact. When the target is a town, the flash and debris land on the near wall. The Cavalry’s sabre, the Trench Infantry’s bayonet and the Infantry’s grenade throw make no gun smoke. The Cuirassier still fires his pistol. In 3D, arrows and bolts stand in the ground round the struck piece for a moment and bring no flash; a heavy hit throws up its own kind of ground beside what it strikes.
