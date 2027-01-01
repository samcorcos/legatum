# Mission progress bars always show (2027-01-01, #5028)

**Maintainer's decision**, from his playtest on turn 146: "when the Coalition
warning popped up it crunched down my missions thing... I wasn't able to see the
progress bars, it felt more like a bug than it did a UI benefit so please don't do
that again... the progress bars should always be there even if the little thing that
says they may Ally against you."

This overrules part of #4234. In windows up to 1400 px tall, a city alert and a
coalition card together used to cut each mission to one line of text. Each mission now
keeps its progress bar under that line at every size, 1000x600 included. If the column
needs room, take it from another card.

Two more changes from the same playtest:

- **A mission's landmark can be started on the turn the mission begins.** "when you
  select a mission and you select a city it should be available that turn, not the
  following term." This covers the Yam Relay Station, the Imperial Diwan, the Walls of
  Constantinople and the Royal Tomb, as #3981 did for world wonders.
- **Target cities are called targets, and the card says there is nothing to choose.**
  He looked for a button to set the target city. The cities are set when the mission
  begins. From the next turn, taking any one counts: every capture mission asks for one
  city. A button would do nothing, so the card now says so and shows each target on the
  map. A capture on the turn the mission begins does not count, and the card says that
  too (the rule itself is unchanged).
