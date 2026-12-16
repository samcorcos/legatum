# 2026-12-16: Engagement queue (#2097 Part 2)

**Decision.** After a turn resolves, the viewer's own team's fights play back one engagement at a time; everything else plays together as before. The binding points come from the design review on issue 2097 ("Part 2 changes"): only your team's engagements are queued, losses before wins; no fight is dropped (beats shorten to a floor of about 0.6 s inside a budget of about 8 s); skip with Esc, a map click or drag, or a `Skip Esc` chip, never Space; the camera pans only to a fight outside the central frame and stops once the player drags, zooms or arms an order; a unit that dies in a later beat stays on the map at its health then until its beat; one playback strip; a row in the Losses card or the report replays its engagement; sounds on the beat; animations Off or reduced motion keep today's behaviour.

Choices made in implementation, not covered by the review:
- **Skip plays what is left at once** instead of jumping to the end: every beat not yet started starts at the moment of the skip, with no more camera moves. Jumping to the end would make the damage tags of the queued fights vanish before they could be read. Skipping a replay ends it.
- **The queue starts when the turn's moves end**, so moves stay first and simultaneous; the turn's payoff moments (founding, building, borders) start then too and do not wait for the queue.
- **Engagements**: fights within 2 hexes of one another, or sharing a unit or a city, are one engagement; the unit that walks in to take a city plays in that city's engagement.
- **Beat length**: each beat holds the stage until its outcome has shown (its last blow, fall or capture), clamped to 0.6–2.5 s; when the sum passes 8 s every beat shortens in proportion, never below 0.6 s. The next beat may start while the last one's smoke fades.
- **The strip** lives in the moment lane, above the Losses card, so it sits where the turn's story is told on desktop and phone.
- **Observers and spectators** keep one clock (no queue): their playback is paced by its own speed control.
- **Replay** works for the latest turn only; a fight line of an older turn report keeps the attacker arrow.

Constants (`app/src/map/combatFx.ts`): `ENGAGEMENT_RADIUS = 2`, `BEAT_MAX_MS = 2500`, `BEAT_FLOOR_MS = 600`, `QUEUE_BUDGET_MS = 8000`, `QUEUE_SAFE_FRAME = 0.6`.

**Why.** Pillar 3 (turns stay short) and Pillar 7 (nobody waits: playback is client-only and planning stays unlocked), against the playtest finding that losses passed unseen for ten turns.
