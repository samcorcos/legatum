# Reactive Fighter-vs-Bomber guard ratios lose to shipped Hard under rules 164

**Date:** 2026-12-22. **Issue:** #2344. **Rules:** 164 (`67178128` + exploratory `air_guard_unseen` gene, reverted).

**Finding.** Lowering Hard's preemptive Fighter guard when no rival aircraft have been seen yet (`air_guard_unseen` ∈ {0, 1, 2}) or lowering its reactive guard cap from 5 to 3 (`air_guard_fighters` = 3) did not win more games on offence and weakened air defence. Keep shipped Hard unchanged (`air_guard_fighters = 5`, `air_front_era = 2`, zero new genes).

**Why preemptive guard already respects being first to Air Power.** In `crates/ai/src/air/front.rs`, `air_front_era = 2` only triggers once a hostile rival reaches Flight's era (or shows aircraft). When Hard is genuinely first to Air Power and rivals are still in earlier eras, `air_front()` is already `false`, so Hard builds zero preemptive Fighters and puts all spare Oil into Bombers. Once a hostile rival enters Flight's era, waiting until their aircraft are sighted or strike arrives too late to build and upgrade Fighters.

**Method.** All three `train` air fixtures (`air-byz`, `air-inca`, `air-germany`; `held_out` untouched), 32 paired salts each (`1..=32`, 96 paired games per bar) via hosted `sim-example.yml` (`hill_suite`, commit `214a1be5`, 0 panics):
- **Offence (`preflight`, `--mode hard --seat-arm only`, `--end 350`, Germany `388`):** runs `50954078923`, `50954083178`, `50954087482`.
- **Defence (`build`, `--mode hybrid --seat-arm off`, fixture `end` 192 / 235 / 308):** runs `50954091638`, `50954096440`, `50954100794`.
- **Arms:** `control` (`unseen=5, seen=5`), `u0` (`0/5`), `u1` (`1/5`), `u2` (`2/5`), `u1s3` (`1/3`), `u2s3` (`2/3`).

### Pooled `train` Offence (`air-*-preflight`, 96 paired games)

| Arm | Seat wins | Strikes ordered/g | Peak Bombers | Seat Bombers built | Seat Fighters built | Post-AP captures/g |
| --- | --- | --- | --- | --- | --- | --- |
| `control` (5/5) | **15/96 (15.6%)** | 25.9 | 2.6 | 5.6 | 7.8 | 3.9 |
| `u0` (0/5) | 11/96 (11.5%) | 27.1 | 2.6 | 5.8 | 7.8 | 3.9 |
| `u1` (1/5) | 14/96 (14.6%) | 27.1 | 2.6 | 5.8 | 7.7 | 4.0 |
| `u2` (2/5) | 12/96 (12.5%) | 28.5 | 2.7 | 6.3 | 8.2 | 3.8 |
| `u1s3` (1/3) | 13/96 (13.5%) | 26.9 | 3.2 | 7.1 | 7.6 | 4.2 |
| `u2s3` (2/3) | 14/96 (14.6%) | 26.7 | 3.0 | 6.8 | 7.0 | 4.0 |

### Pooled `train` Defence (`air-*-build`, 96 paired games; lower seat wins/strikes is better)

| Arm | Seat wins | Strikes ordered/g | `air-inca-build` strikes/g | `air-germany-build` strikes/g | AI Fighters built |
| --- | --- | --- | --- | --- | --- |
| `control` (5/5) | **0/96 (0.0%)** | **42.8** | **5.0** | **77.2** | 12.4 |
| `u0` (0/5) | 1/96 (1.0%) | 76.3 | 20.2 | 160.2 | 10.0 |
| `u1` (1/5) | 0/96 (0.0%) | 44.8 | 13.6 | 78.6 | 10.3 |
| `u2` (2/5) | 0/96 (0.0%) | 51.3 | 22.9 | 85.0 | 11.4 |
| `u1s3` (1/3) | 0/96 (0.0%) | 45.3 | 15.5 | 72.4 | 7.9 |
| `u2s3` (2/3) | 0/96 (0.0%) | 54.0 | 23.1 | 94.3 | 8.8 |

**Takeaway.** Under rules 164's wider Fighter guard radius and weaker Bomber strike (#2312), shipped Hard already stops the `train` human Bomber rush at `0/96` wins and `42.8` strikes/game. Shifting Fighter production into extra Bombers (`u1s3`/`u2s3`: seat Bombers built `5.6 -> 7.1`, peak Bombers `2.6 -> 3.2`) did not convert into more wins (`13–14/96` vs `15/96`), while cutting preemptive Fighters opened a `2.7×–4.6×` strike window on `air-inca-build` (`5.0 -> 13.6..23.1`) and doubled `air-germany-build` strikes at `u0` (`77.2 -> 160.2`, `0/32 -> 1/32` wins).
