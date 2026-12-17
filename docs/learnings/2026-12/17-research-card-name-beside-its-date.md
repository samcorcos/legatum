# A research card's name and its date share 264 px (2026-12-17, issue 2133)

A queued card on the research tree puts the name and the date on one row, and the date keeps 16 px clear of the
order badge. Measured in Chromium with the game's fonts:

- The card is 288 px wide. On the roomy size (cards 110 px tall or more, e.g. 1280x800 and 1440x900) the name is
  21 px Cormorant and has 163 px beside "Done turn 283" (75 px), and only 131 px beside a one-line
  "After the game ends" (107 px).
- Seven names are wider than 131 px at 21 px, and three are wider than 163 px: Autonomous Systems (179 px),
  Military Engineering (172 px) and Mechanised Warfare (168 px). At 19 px the widest is 162 px, which is why
  1000x600 (19 px names) only wrapped beside "After the game ends".
- A wrapped name costs a 22 px line, and the card's benefits then step down to dense type.

What fixed it, without touching the layout or the wording: "After the game ends" wraps to two balanced lines
(64 px wide, 24 px tall, the head centred on it), and a name that still wraps steps down two sizes (`data-name`: 21 to 19 to 17 px on the roomy size, 19 to 17 to 16 px elsewhere), measured in the same layout effect that sets `data-density` and before it. Widening the card by
16 px would have left Autonomous Systems 0.3 px from wrapping and moved every prerequisite line.

Result on a whole-tree queue: wrapped names 8 to 0 at 1440x900 and 1280x800, 4 to 0 at 1000x600; no card got
denser, and four cards at 1440x900 went from dense back to normal type.

To measure a name's natural width, clone the `<b>` with `white-space: nowrap; position: absolute` inside its own
head: the width of a wrapped flex item is the space it was given, not the text's width.
