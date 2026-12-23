# Where the simulator screenshots' time went (2026-12-23)

- **Read the per-page log before making a replay shorter.** The pages with a game moment took 72 to 147 s, but the replayed
  turns were 4 to 7 s of it. The tour waited for the turn's summary to leave, and `NativeGame.showSummary` never hides a
  summary while a moment covers it, so each wait ran to its 60-second limit and went on without a word. A wait whose
  result is ignored hides this: log it, or make it fail.
- **One app launch per page is worth its 3 seconds.** The page files keep private flags (`heldSummary`, `openRow`,
  `FightStop.caught`) that say a page was reached. A second page in the same app would find them already true, and its check would
  prove nothing.
- **Two simulators at once share more than the Mac.** The test accounts server saw one email from both, so each tour would have
  used up the other's sign-in codes and synced over its game; each width now has its own account. Crash reports carry the
  same app name, so the pid tells them apart.
