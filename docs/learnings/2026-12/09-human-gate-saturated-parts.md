# Human gate: checkpoints are all-or-nothing and Proxy v7 is saturated (2026-12-09)

A single-arm `human_bench.py run --mode all` on rules 124 (master `7fc74e5`):

- **Checkpoints:** each of the 12 checkpoints gives the same outcome in all 16 runs (0/16 or 16/16); only the score varies. Run-level McNemar treats 192 runs as independent, but the test really holds 12 yes-or-no answers. A candidate fails the checkpoint part only by flipping whole checkpoints. More runs per checkpoint add nothing; more checkpoints would.
- **Proxy v7:** Hard stops it in 16 of 16 games and the Proxy wins none. The Proxy part can only catch a large regression.
- **Recorded games** are unchanged from the rules 121 baseline within noise (rome-3 race cities 2.7 -> 3.5).

Implication: for Hard AI changes, the recorded-game part and hosted censuses carry nearly all of the signal today. Making the gate stronger means more checkpoints and a stronger Proxy, not more runs.
