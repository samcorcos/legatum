# A city is not a stationary camp guard (#448)

The Celtic `contest_hold` path prices a camp whose guard never heals or leaves. Applying
that force-sizing rule directly to a city would ignore city health, walls, healing and
relief. The candidate in #453 instead uses the shared siege forecast for a city and the
coordinated assault planner for local attacks, with separate approach tiles.

City nomination matches the current owner's actual public held VP sources to a known
city: held captured capitals, Great Works, Colonia, royal tomb, Yam Relay Station and
Imperial Diwan. A public goal marker alone does not invent unknown city data or a route.
Permanent Age/sack points do not disappear on capture. Several held sources in one city
are summed before testing whether the loss exceeds the team's hold margin.

This is a candidate, not a proven AI improvement. The existing `contest_leader` screen
counts nearby armies/campaigns rather than actual city captures or hold resets, and all-AI
results do not replace the private designer-seat gate. The required cells/tapes remain
unavailable, as already tracked in #386/#370. See the candidate's report under
`docs/sim-results/ai-quality/vp-hold-city-contestation/`.

Before the candidate ships, update the matching `ai-architecture.md` rules reference
with this behavior; its current open pillaging change (#426) owns that file, so #453
keeps its documentation isolated until the collision clears. The required shared
`plans/ai-war-progress.txt` session entry likewise waits for the overlapping AI work.
