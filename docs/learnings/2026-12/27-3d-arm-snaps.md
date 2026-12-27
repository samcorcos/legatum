## 2026-12-27: Arms that turned over in a 3D strike

- **Half a turn is a coin toss unless the last row is asked.** The builders pick the roll of a forearm and a hand for each row alone, and two
  rolls half a turn apart suit it equally well. In 21 of the 29 people and rider packs an arm turned by 55 to 180 degrees from one row to the
  next. The Rifleman's left hand went from above his rifle to below it. A new builder should keep each roll near the one before.
- **It can be put right in a finished pack.** The joints can be worked out from the poses, so `tools/art/tabletop/roll.py` spreads each
  turn over the rows round it and leaves shoulder, wrist, weapon and the row of the hit where they were. Run `idle.py --verify` after it:
  that finds a joint that came apart.
- **Look at turns, not only at places.** Elbows and wrists moved smoothly all along, so a check of how far joints move finds nothing.
- **Not every jump is a fault.** Arrows and flashes wait out of sight and jump on purpose, so `tableStrike.test.ts` looks at the body's bones only.
  Its limit, 70 degrees a row, is just over an archer's arm as he looses.
