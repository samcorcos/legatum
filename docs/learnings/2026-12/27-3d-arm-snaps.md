## 2026-12-27: Arms that turned over in a 3D strike

- **Half a turn is a coin toss unless the last row is asked.** The builders pick the roll of a forearm and a hand for each row alone, and two
  rolls half a turn apart suit it equally well. In 21 of the 29 people and rider packs an arm turned by 55 to 180 degrees from one row to the
  next. The Rifleman's left hand went from above his rifle to below it. A new builder should keep each roll near the one before.
- **Turn back what is only half a turn off; blend nothing but the rest.** Whole runs of forearm rows were off by exactly half a turn. Blending
  across them spoils good rows and wrings the arm. `tools/art/tabletop/roll.py` first picks between the two rolls for the whole strike, then
  spreads what is left over a few rows.
- **A hand turns on what it holds.** The first repair turned hands about the wrist. It cured every snap and passed the snap check, but the
  Legionary's fist hung beside his pilum for a quarter of a second, and only looking at it showed that. Turn the hand about the palm's place on
  the weapon and let the wrist and elbow follow. `roll.py` now refuses a pack in which a palm leaves its weapon.
- **Look at turns, not only at places.** Wrists and nearly all elbows moved smoothly all along, so a check of how far joints move finds next to nothing.
- **Not every jump is a fault.** Arrows and flashes wait out of sight and jump on purpose, so `tableStrike.test.ts` looks at the body's bones only.
  Its limit, 70 degrees a row, is just over the Composite Archer's arm as he looses (69).
- A finished pack is enough for this: its joints can be worked out from the poses. Run `idle.py --verify` after it.
