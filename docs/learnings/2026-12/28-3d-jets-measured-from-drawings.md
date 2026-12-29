## 2026-12-28: Jets measured from three-view drawings (#3745)

- **Write shapes as thousandths of the real length, read straight off a side and a top view.** The first renders already read as the real types; the earlier versions, shaped by eye, took rounds of fixes and mixed parts of several aircraft. Views of one drawing can disagree (the F-86F's tail tips are at 0.143 of the length in front, 0.180 from the side), so compare them before trusting one number.
- **Paint each texel by its place on the aircraft.** Give the shape as a formula of two shares, use the shares as the paint's coordinates, and run the same formula for every texel. Panel lines, gun ports and doors then go on at the drawing's own coordinates and meet across parts.
- **The stand's head follows the body.** Its corners hang partly on the body's bone, so a body that slides far to the side pulls the stand into an arm. Bank and pitch about the stand's head, and keep a fall's shift within about 5 units.
- **An aircraft may have a `march` clip.** The renderer eases it out of and into the lean it gives aircraft at rest. One hex plays half the clip, so bank right in one half and left in the other.
- **The bench plays clips on its own.** Trace a clip from the game's event to the screen before claiming that a player sees it. `strike` and `fall` play in the game through `airFlights.ts` (#3767).
- In a fall, lift each row until no corner is under the stone, or the grass beyond its rim: `landed` in `jet_kit.py`. The key poses can then simply ask for lower than the ground.
- `look.py` at a low lean: `--lean 22 --up 10 --zoom 9 --crop .3,.0,.4` shows intakes, pipes and undersides.
