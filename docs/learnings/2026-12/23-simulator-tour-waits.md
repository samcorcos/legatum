# Where the simulator screenshots' time goes (2026-12-23)

- **Two simulators at once swamp a CI Mac.** In five one-simulator runs the middle page took 7 to 10 s. With both at once it
  took 27 s, and the average was 45 s: the app's own steps hardly changed, but starting the app and taking the picture
  went from 2 to 5 s to 20 s. The runner has 3 cores; load stood at 520 to 710, with up to 2.4 GB of swap in use. Starting both during the
  compile took 13 minutes, against 5 to 6 for the compile and one start. A page that mostly sleeps is not free: the
  simulator under it is a whole phone.
- **Read the per-page log before making a replay shorter.** The pages with a game moment took 72 to 147 s, but the replayed
  turns were 4 to 7 s of it. The tour waited for the turn's summary to leave, and `NativeGame.showSummary` never hides a
  summary while a moment covers it, so each wait ran to its 60-second limit and went on without a word. A wait whose
  result is ignored hides this: log it, or make it fail.
- **One app launch per page is worth its seconds.** The page files keep private flags (`heldSummary`, `openRow`,
  `FightStop.caught`) that say a page was reached. A second page in the same app would find them already true, and its
  check would prove nothing.
