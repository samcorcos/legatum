## 2026-12-28: to test a movement on the 3D map, compare two boards with one history

- **A board that grew and one opened afresh are not the same to the pixel.** With one view and nothing moving, 12 pixels of 345,600 differed by more than one level on the Mac's runner, also on a stopped clock (#3650). `a_game_that_grew_looks_like_the_same_game_opened_afresh` first shows both boards every view, so that both hold the same paint.
- **For an effect, send both boards the same packets and views, and keep the effect off in one.** At rest they must then match: the settling tests ask for 0 pixels that differ by more than one level in a channel, and drew so on Intel and Vulkan.
- **`shores` in `tests/board.rs` needs at least one unknown hex.** A map known from end to end stops the test before it draws, and on a machine without graphics it only says that it was skipped.
