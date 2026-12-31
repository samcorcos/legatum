## 2026-12-31: A page can go 2 seconds without a frame while its timers run (#4490)

- **Measured:** on a GitHub Mac, each of the 12 times one test opened the 3D map, the page of the test beside it drew no frame for 1.1 to 2.4 seconds. A one-second fight replay once got its first frame after 1.24 seconds.
- **How that can fail a test:** the hosted attack test looked for the fight strip once per frame, and a timer takes the strip down when the replay ends. With no frame in that second, the timer can remove the strip before the first look. This could explain the failure in #4490, but that run's log has no frame times to prove it.
- **Changed:** the test moves the replay's end far off, waits for a frame that finds the strip up, then starts the replay again at its own length.
- **For other tests:** don't look once per frame for something that a timer removes. Hold its end until it has been seen.
