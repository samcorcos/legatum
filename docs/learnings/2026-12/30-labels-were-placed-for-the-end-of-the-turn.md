## 2026-12-30: 3D battle labels were placed for the end of the turn, so they hid the attacker (Refs #3745)

- **Cause.** `tableCueSpot` lays labels out with everyone at rest after the turn, so that none jumps. A winner already counts as standing on the
  emptied hex, and nothing told the placement where he stands as he strikes. "Destroyed" lay over the attacker, or over a tank's muzzle.
- **It depends on the direction and on whether the attacker lost health.** His own number takes the space on his side first and sends the word to
  the other side. With a loss the word covered attackers striking north-east, without one those striking north-west. A film of one direction, or of
  a fight without a loss, shows only half of it.
- **Critics said it lay over the falling body.** Measured pixel by pixel, a single fight's word covered at most 4% of the body. Measure before
  fixing what a picture seems to show.
- **What a fight shows is known from the plan** (`fightSpace.ts`, `contactPlace`), so it can be avoided without a label moving during the fight.
  After the playback the numbers outlive `fx`. Read the plan from `ended` then, or they jump back.
- **Compare a label with the flag as drawn, not at rest.** Both move with a unit that lunges. Against the resting flag a label seemed to cover 39%
  of it, and covered none.
- **Turning a winner's feet is not worth a mesh change at this size.** The foot lifts 1.1 map units, less than a pixel. Turning on the spot instead
  of stepping moves the feet by 4 px at most at zoom 1.25.
- **Test for covering with the words, not with the box that keeps labels apart.** That box has 3 px of empty margin. With it, in 62 of 718 fights where
  nothing was hidden a label moved anyway; with the words alone, 11. A muzzle counts only while it flashes: a shot has long left it when the result appears.
- **Keep the resting place apart from the drawn one.** A label drawn at the edge of the screen is clamped, so its place minus the movement is not where
  it rests. Worked back that way, a number changed sides while its unit charged in from the edge.
- **Measure again after a change** with the command at the top of `app/src/map/fightSpace.test.ts`: 864 fights, with and without this rule.
- **A mark that moves later moves the label that avoids it.** #4491 gives a resource medallion its place back once the winner has left the hex. The
  labels of his fight still show then, and with a resource on every tile "Destroyed" jumped in 11 of 72 fights. `render.ts::struckFrom` holds the
  medallion until those labels have faded.
- **A model's size is not in its pack.** Tanks, guns, aircraft and boats are drawn larger (`crates/render/unitScale.json`, #4439). `fightSpace.ts` takes the
  size from `pieceShape` and `groundScale`, and its test sizes the meshes the same way and checks that each striker fits the room kept for him.
