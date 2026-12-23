# Native sounds: decided in Rust, played in Swift

Date: 2026-12-23
Issue: #2752.

- **One place decides.** `crates/native/src/sound.rs` ports the web's turn feedback, stings, battle cues and land sound. The player's report of the turn is already cut to what their team saw, so nothing out of sight can sound. Swift gets a file, a level, a speed and a delay.
- **Battle sounds need the map's clock, not the turn's.** The map takes a turn up on its first frame after it, and a tap skips the waiting fights. So the map hands them out (`legatum_map_sounds`, asked after each frame), and a skip sends the whole remaining list again to replace the first. Reduce Motion has no fight plan, so it has no battle sounds, as on the web.
- **Read a turn's beats before `queue_moments` takes the moments**, or no beat knows that a moment will give the buzz, and the player feels it twice.
- **A new turn clears the plan.** Comparing the orders before and after a request must skip that case, or End turn sounds like an order.
- **A looping sound outlives its game** unless it is stopped where the session is freed (`EngineSide.endGame`): once the session is gone the map is never asked again. The map forgets which land it named each time a game is shown, so the next game's loop starts.
- **`AVAudioPlayer.rate` keeps the pitch** (it stretches time); the web's `playbackRate` bends both.
