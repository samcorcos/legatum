## 2026-12-31: caravans that turn round before a fight (#4465)

- **Give the one that turns a road of its own.** `Way::back` in `caravans.rs` joins a little of the road behind it, a loop and
  the road home into one new road. Steering, gateways, fading and passing then work as on any road. The first version kept a
  turn as a separate state and took about 400 lines. This one takes 175 with everything else.
- **Look ahead in time before turning.** `touches` follows everyone along their roads until the caravan is home. A check of the
  present moment is not enough, because a loop takes about ten seconds.
- **Do not count those who come the other way after the loop.** With them in the check, half of all turns found no room
  on random networks. Without them it was about 5% with ordinary traffic.
- **One search in each frame.** When every caravan looked for room in the same frame, a closing town cost 10 to 28 ms on
  crowded networks. One search a frame, places far apart passed over together, and a count that stops at the best so far
  brought that to 1 ms, and to 3 ms with every road as full as it gets.
- **Test on random networks, and decide on real saves.** Networks reach junctions and bends that a test with one road misses,
  but they are far busier than a real game. There a caravan forced to turn at the last place could touch others for half a
  minute. In the three densest saves in the repository, closing every town in turn, nobody touched for more than a
  second.
- **Settle what the player should see before building it.** Waiting was built, reviewed and then dropped, because the
  maintainer wanted traders to head for safety.
- **During playback the board shows towns as they were a turn ago.** A rule that holds for the whole turn reads the view the
  turn ends in (`RenderInput.settled`), or it changes in the middle of the playback.
- **A road without goods is not empty at once.** Those on it finish their trip, so a drawing test that expects no more
  frames must first let the last one arrive.
