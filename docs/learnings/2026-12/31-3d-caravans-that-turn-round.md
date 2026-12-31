## 2026-12-31: caravans that turn round before a fight (#4465)

- **Give the one that turns a road of its own.** `Way::back` in `caravans.rs` joins a little of the road behind it, a loop and
  the road home into one new road. Steering, gateways, fading and passing then work as on any road. The first version kept a
  turn as a separate state and took about 400 lines. This one takes 140.
- **Look ahead in time before turning.** `free` follows everyone along their roads until the caravan is home. A check of the
  present moment is not enough, because a loop takes about ten seconds.
- **Do not count those who come the other way after the loop.** With them in the check, half of all turns found no room
  on random networks. Without them it was 4% with ordinary traffic.
- **Test on random networks, not on one road.** They found fights at junctions, towns and bends that tests with one
  road miss.
- **Settle what the player should see before building it.** Waiting was built, reviewed and then dropped, because the
  maintainer wanted traders to head for safety.
- **During playback the board shows towns as they were a turn ago.** A rule that holds for the whole turn reads the view the
  turn ends in (`RenderInput.settled`), or it changes in the middle of the playback.
- **A road without goods is not empty at once.** Those on it finish their trip, so a drawing test that expects no more
  frames must first let the last one arrive.
