# 2026-12-16: Engagement queue (#2097 Part 2)

**Decision.** After a turn resolves, the viewer's own team's fights play back one engagement at a time; everything else plays together as before. The binding points come from the design review on issue 2097 ("Part 2 changes"): only your team's engagements are queued, losses before wins; no fight is dropped (beats shorten to a floor of about 0.6 s inside a budget of about 8 s); skip with Esc, a map click or drag, or a `Skip Esc` chip, never Space; the camera pans only to a fight outside the central frame and stops once the player drags, zooms or arms an order; a unit that dies in a later beat stays on the map at its health then until its beat; one playback strip; a row in the Losses card or the report replays its engagement; sounds on the beat; animations Off or reduced motion keep today's behaviour.

Choices made in implementation, not covered by the review:
- **Skip plays what is left at once** instead of jumping to the end: every beat not yet started starts at the moment of the skip, with no more camera moves. Jumping to the end would make the damage tags of the queued fights vanish before they could be read. Skipping a replay ends it.
- **The queue starts when the turn's moves end**, so moves stay first and simultaneous; the turn's map effects (founding, building, borders) start then too and do not wait for the queue.
- **Engagements**: fights within 2 hexes of one another, or sharing a unit or a city, are one engagement; the unit that walks in to take a city plays in that city's engagement.
- **Beat length**: each beat holds the stage until its outcome has shown (its last blow, fall or capture), clamped to 0.6–2.5 s; when the sum passes 8 s every beat shortens in proportion, never below 0.6 s. The next beat may start while the last one's smoke fades.
- **The strip** lives in the moment lane, above the Losses card, so it sits where the turn's story is told on desktop and phone.
- **Observers and spectators** keep one clock (no queue): their playback is paced by its own speed control.
- **The Losses card steps aside during a replay** on purpose, so the strip and the card never stack; the **turn's story cards wait for the queue** as the Losses card does, so no timed card covers the map's central frame while a fight plays (UI review of #2119). A timed story card already up also steps aside for a replay and comes back after it, unless you opened the report or took the map meanwhile (2026-12-22, PR #2571). Return during the replay also ends the story, since it takes you on in the game (Return on the strip's Skip only skips); an Esc pressed twice to skip the replay does not close the card that came back (it ignores Esc for 0.6 s, and a held key); and the Losses strip comes back with the story card, at the end of the fight (2026-12-22, issue 2462).
- **A fight under a panel brings the camera too** (2026-12-24, issue 2428, PR #3029). This amends "only to a fight outside the central frame": inside it, the camera also moves when a panel covers the fight's tile. Any move goes to the middle of the map, or the clear spot nearest it (`queueCamera.ts`). When it stops is unchanged.
- **The fight's words count too, and the report makes way for the strip** (2026-12-24, issue 2428, PR #3035). The panel check leaves room for "Destroyed" (at least 40 px), not only the tile. Of two clear spots about as near the middle, the camera takes the one on the fight's side. An open turn report starts below the fight strip while fights play.
- **Opening the report brings the camera too, and Esc does one thing at a time** (2026-12-24, issue 2428). A report opened during a fight makes the camera look again, so the fight on stage stays clear of it where there is room; with no clear spot, a fight inside the frame stays put. With the report open, the first Esc only skips the fights, as a click on Skip does; the next closes the report. An Esc that closes How to Play, Research, Cities, Diplomacy or the victory panel leaves the fights playing, and so does one that closes a tooltip or a dialog. With a unit or city selected, the first Esc only skips and the next deselects; both hold before the first fight's strip is up too, and an Esc pressed on a focused button also returns focus to the map. An Esc in a text field is the field's, and one while the Lens sheet is open closes the sheet, wherever focus is. The second click of a double click on Skip does nothing, however long it is held.
- **A fight stays until its last damage figure has been seen** (2026-12-24, issue 2428). This amends "Beat length": when the budget has room, a beat also waits until its last figure has shown for 0.9 s, still within 2.5 s. The waits only use what is left of the 8 s; once the fights alone fill it, they shorten as before. The last fight waits too, so the turn's cards don't cover its number; that wait is kept even past the 8 s.
- **Replay** works for the latest turn only; a fight line of an older turn report keeps the attacker arrow.

Constants (`app/src/map/combatFx.ts`): `ENGAGEMENT_RADIUS = 2`, `BEAT_MAX_MS = 2500`, `BEAT_FLOOR_MS = 600`, `QUEUE_BUDGET_MS = 8000`, `QUEUE_SAFE_FRAME = 0.6`, `CUE_MIN_MS = 900`.

**Measured timings.** From the dumped events of two late-game human Russia playtests: the 2b game (6 empires) and a second, 8-empire game. Their replay tapes are not in the repo. These are god-view events, so they are an upper bound on what the player sees. Each line gives the battles, then today's whole-turn length, then the queue: moves end, the beats (L for a loss, W for a win, each with its hold), the queue's end and the whole turn.

| Turn | Battles | Today | Moves end | Beats | Queue ends | Whole turn |
| --- | --- | --- | --- | --- | --- | --- |
| 2b T189 (bombers on Russian tanks) | 11 | 5.6 s | 1.4 s | L2.5 L2.5 L0.9 W1.6 | 8.9 s | 9.8 s |
| 2b T188 | 12 | 5.6 s | 1.4 s | L2.0 W2.0 W1.1 W1.8 W1.2, cut to the 8 s budget | 9.7 s | 10.8 s |
| 2b T166 | 12 | 5.2 s | 2.4 s | L2.1 L2.4 W0.7 | 7.6 s | 8.7 s |
| second game T164 | 9 | 3.1 s | 1.1 s | L1.8 W1.6 | 4.5 s | 5.4 s |
| second game T177 | 7 | 3.3 s | 0.5 s | L1.9 W1.5 W1.1 | 5.1 s | 6.2 s |

No beat reached the 0.6 s floor on these saves. No other late-game save with many losses was available here.

**Why.** Pillar 3 (turns stay short) and Pillar 7 (nobody waits: playback is client-only and planning stays unlocked), against the playtest finding that losses passed unseen for ten turns.
