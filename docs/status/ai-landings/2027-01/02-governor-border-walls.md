## 2027-01-02 Province governors build border Walls and free Production boosters (#5371)

Province governors now build unfinished base Walls in border cities (within 4 tiles of a living, non-allied empire's remembered land in `tile_memory`), first at War and at unfocused worth 11 at Peace, and build a Production booster first whenever `booster + target` finishes no later than the target alone (skipped for Egypt's Nile and for Walls under attack). `crates/ai/src/provinces.rs::open_to_orders` now counts a started Walls bar (`!c.walls && (c.walls_hp > 0 || c.walls_level > 0)`) as work under way so AI empires do not replace a governor's half-built Walls without an emergency.

### Paired human benchmark (`tools/sim/human_bench.py run --mode all`)

Compared baseline `d40f8eb8e7` (`master` before #5371) against candidate `governor-walls` (`66ad6f0a34`, rebased cleanly to `8fd9fb3224` with zero logic changes) on AWS Batch (`threads = 4`, all 3 parts: Proxy, Checkpoints, Replay).

**Result: `Gate: PASS`** (`0/0` panics, `0/0` stalls/draws).

| Part | Metric | Baseline (`d40f8eb8e7`) | Candidate (`governor-walls`) | Delta |
|---|---|---:|---:|---|
| Proxy-vs-Normal (16p, 6-player random full roster, seeds `1..16`) | Normal stop rate | 16/16 (100.0%) | 16/16 (100.0%) | +0.0 pp (`+0/-0`, `p = 1.0000`) |
| Proxy-vs-Normal | Proxy survival rate | 6/16 (37.5%) | 3/16 (18.8%) | -18.8 pp (observed on N = 16; not proven) |
| Proxy-vs-Normal | Game length (median / mean) | 271 / 264.8 turns | 275 / 280.7 turns | +4 median / +15.9 mean turns |
| Checkpoints (14 checkpoints, 224 paired runs) | Pooled hold/win rate | 98/224 (43.8%) | 98/224 (43.8%) | +0.0 pp (`+0/-0`, `p = 1.0000`) |
| Checkpoints (`held_out`, 3 checkpoints, 48 runs) | Pooled hold/win rate | 16/48 (33.3%) | 16/48 (33.3%) | +0.0 pp (`+0/-0`, `p = 1.000`) |
| Checkpoints (`war-india-sparta-t142`) | Mean score | — | — | +1.9 score |
| Replay (4 recorded human games, 256 pooled runs) | All 35 rows (hybrid/storm/race) | — | — | +0.0 across all 35 rows |

### Expected pacing impact

Border province cities spend 100 Production on base Walls before late-tier economic and science buildings, which slightly lengthens full games (observed median 271 to 275 turns and mean 264.8 to 280.7 turns in the 16-game proxy sample). The Proxy survival drop (6 of 16 down to 3 of 16) is reported as observed rather than proven at N = 16. All 12 determinism tests in `tools/sim/repin.sh` pass with zero fixture tape diffs.
