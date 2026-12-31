# The Mac wait in CI is test work, not setup or job layout

Measured for #4392 on 30 December: every `ci.yml` run created 16:30 to 20:30 UTC (212 runs, 181 `map-3d` jobs that got a Mac, 1,170 Mac minutes), plus the test logs of older runs. No CI change came out of it.

- **The Macs were full.** All five were busy for 187 of 280 minutes. The typical wait was 10 minutes.
- **About 85% of a Mac job is tests.** Setup is about 70 seconds of a 6.8-minute job. Runs whose pull request passed used 66% of the minutes, failed ones 19%, `master` 8% and cancelled ones 8%.
- **Pairing tests seems to help little on a hosted Mac.** The same 37 tests took 534 seconds in total with one worker (26 December) and 988 with two (27 December): 1.08 times the work done. Three workers were slower (#3471). CI also moved to a quicker-to-build, slower-running browser build between those days, so pairing may do somewhat better than that. Count test seconds, not workers, when you add a test there.
- **The five online 3D tests (#4356) add about 2.1 Mac minutes to every full run.** Replaying the day's queue with them roughly doubles the typical wait, from 12 to 23 minutes.
- **The number of runs matters most.** In the same replay, 30% fewer runs cut that wait to about 3 minutes with nothing else changed. One Mac job per run instead of two takes 6 minutes off a typical run when the Macs are full, and adds 1 to 3 when they are not.
- **Opening the 3D map is about 60% of the test time (an estimate).** The ordinary tests start to open it 72 times a run and reach a first picture 63 times. Fitting hosted test times to local ones gives about 10.8 seconds for each on a hosted Mac with two tests side by side. The processor is the limit: over half of an opening was the map's own WASM shaping mountains and land.

The replay is first come, first served on five Macs. It gave a typical wait of 12.1 minutes where the real one was 10.3, so trust the direction more than the minutes.

## One small helper cost more than the noise and the hills

A mountain asks how far a place lies from each of its crests, up to several dozen times for every sample of land. CI builds the map for size, so that helper (`board::peaks::off`) stayed a function call, with two divisions whose results it often threw away. The compiler also kept `[a, b].map(..)` and `array::from_fn` as calls there. Written out and inlined, with the divisions done only when needed, the same sums take under half the time. A town's plan also worked out the sine and cosine of each house's turn again at each of 5,184 places, though the house already kept them.

- **Speed on one Mac:** shaping six random maps fell from 4.6 to 2.1 seconds. Opening a turn-203 game with the processor slowed four times took about 11% less time, and the map's WASM 18% less (medians of 12 old and new pairs, on a busy machine).
- **Same land and towns:** every height, rock value and slope matched bit for bit on 18 random maps, compared between the two WASM builds. So did 24.8 million distances from the houses of a town. Whole pictures were not compared; the render tests pass.
- **No saving was seen on hosted Macs.** The speed above was measured on one local Mac. The prediction was about 20 seconds off each `map-3d` job, and 20 more from #4494. In the last 30 passing jobs before #4466 and the first 30 after #4494, the median test step went from 343.5 to 352.5 seconds in job 1 and from 338.5 to 369 in job 2. Other changes merged in between, so this doesn't show that the two made the jobs slower. The code stays, because it opens the map faster locally with the same output.
- **Undo it if** any drawn picture changes.
- **Before you optimise WASM built for size, profile it by function.** Look for tiny helpers and array adaptors near the top. A native build is optimised for speed instead, so its profile can look different.
