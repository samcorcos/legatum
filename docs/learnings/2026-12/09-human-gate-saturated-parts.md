# Human gate: uniform checkpoint outcomes and a saturated Proxy v7 baseline (2026-12-09)

A single-arm `human_bench.py run --mode all` on rules 124 (master `7fc74e5`):

- Each checkpoint produced the same outcome in all 16 runs of this baseline (0/16 or 16/16). Scores still varied. The paired gate counts individual run flips, so a partial loss can fail it. For example, six losses and zero gains yield an exact McNemar p-value of 0.03125. Repeated runs can detect partial changes, while new checkpoint positions broaden coverage.
- **Proxy v7:** Hard stops it in 16 of 16 games and the Proxy wins none. The Proxy part can only catch a large regression.
- **Recorded games** are unchanged from the rules 121 baseline within noise (rome-3 race cities 2.7 -> 3.5).

Adding checkpoint positions and improving the Proxy would broaden coverage alongside the recorded games and hosted censuses.
