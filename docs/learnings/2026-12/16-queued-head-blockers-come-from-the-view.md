# A queued build's blocker comes from the view, not from the item's kind

2026-12-16, #2045.

This Turn said "Lucerne can't start its Granary: choose another build" on the turn-203 save, and the next turn's report said Lucerne completed it. `turnFlow.ts::waitingReason` guessed the reason from the item's kind: any queued unit was "no room for it", any queued building "choose another build". Nothing checked whether the item was blocked at all.

A city can sit with nothing in production and a queue behind it in four states, and the view tells them apart:

- The item is not in `detail.options`: the city can no longer build it, and core drops it when the turn ends ("Bern skipped queued Castle: Build Upgrade Walls instead" on the same save). The city needs a new choice.
- Its option has `resource_blocker`: it waits for a strategic resource and starts by itself.
- Its option has `no_room`: a unit with no room, from core's `placement_blocker` (since #2799; before that `buy_block`, which other reasons can hide).
- None of these: nothing blocks it. Core's `advance_queue` starts it in the next production phase, so it is not a decision. Old saves hold this state; a lost wonder race creates it too, and that city still asks for a choice.

The city panel's tag and line and the city list's label guessed the same way until issue 2051. All three surfaces now read one check, `forecastWarnings.ts::queueHeadBlock`; a new surface that names a waiting queue uses it too. The Cities overview, the tile card and the map banner still say "waiting" or "Queued" for any queue with nothing in production.

Checked against the real save by loading it into the WASM engine in a throwaway test and ending the turn: Lucerne gained its Granary, Bern's Castle was dropped.
