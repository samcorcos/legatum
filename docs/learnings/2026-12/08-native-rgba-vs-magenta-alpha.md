## 2026-12-08: native RGBA vs. `#FF00FF` magenta keying on Quarry, a vehicle, and a thin-weapon figure (#1180, #1182)

- **Context:** Earlier transparency attempts (`2026-12-03`) returned a semi-opaque grey-white haze (no `alpha == 0` pixels). After Nano Banana 3 became available in Google Antigravity (`image-generator`), we measured native RGBA output against our existing white-key (`tools/art/mill_assets.py`) and `#FF00FF` magenta-key (`tools/art/unit-art.py` + `wonder-art.py::key_magenta` / `--edge-key`) routes using one unified script across three subjects:
  1. **Quarry blocks + hoist (#1180 pilot, measurement only):** 2 generations (1 draft rejected -> v2 measured).
  2. **Armoured scout car (dusty glass, dark tyres, cast shadow on cream stone base, #1182):** 1 generation native RGBA (0 rejects), 1 generation `#FF00FF` magenta (0 rejects).
  3. **Classical archer (composite bow, thin taut bowstring, arrow on cream stone base, #1182):** 3 generations native RGBA (2 rejects -> v3), 2 generations `#FF00FF` magenta (1 reject -> v2).

### Raw and cleaned measurements

Metrics: connected alpha components (`a >= 20`), corner alpha, border max alpha, `a == 0` and partial-alpha (`1..254`) share, pale boundary rim pixels (`lum > 205`, `sat < 40`, `a >= 40` adjacent to `a < 40`), and magenta-leaning pixels inside the mask (`R - G > 8` and `B - G > 8` for `a >= 40`). Native route cleaning zeroes `a < 4` before `unit-art.py::fit`. Magenta route uses `wonder.key_magenta` for the vehicle and `unit-art.py::key_edge` (`--edge-key`) for the archer.

| Subject & route | Stage | Size | Comps | Corners alpha | Border max | `a==0` / partial | Pale rim | Magenta inside mask |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Quarry native (#1180) | raw | 1024×1024 | — | `[0,0,0,0]` | 2 | 81.7% / 1.1% | 16 / 4632 | — |
| Quarry native (#1180) | cleaned | 192×192 | — | `[0,0,0,0]` | 0 | — | 0 / 797 | — |
| Quarry white-keyed (#1180, 12 shipped) | cut | 165–198 px | — | `[0,0,0,0]` | 0 | — | 0 / all 12 | — |
| Vehicle native | raw | 1024×1024 | 1 | `[0,0,0,0]` | 2 | 64.2% / 0.8% | 225 / 2267 | 1 / 369678 |
| Vehicle native | cleaned 256 | 256×256 | 1 | `[0,0,0,0]` | 0 | 53.2% / 3.2% | 57 / 633 | 0 / 29982 |
| Vehicle native | cleaned 48 | 48×48 | 1 | `[0,0,0,0]` | 0 | 51.7% / 13.7% | 12 / 109 | 0 / 1026 |
| Vehicle magenta (`key_magenta`) | keyed raw | 1024×1024 | 2 | `[0,0,0,0]` | 0 | 72.5% / 1.0% | 192 / 2114 | 0 / 287925 |
| Vehicle magenta (`key_magenta`) | 256 | 256×256 | 2 | `[0,0,0,0]` | 0 | 59.9% / 3.3% | 55 / 625 | 0 / 25587 |
| Vehicle magenta (`key_magenta`) | 48 | 48×48 | 2 | `[0,0,0,0]` | 0 | 58.9% / 12.3% | 12 / 104 | 0 / 874 |
| Archer native | raw | 1024×1024 | 1 | `[0,0,0,3]` | 3 | 82.3% / 1.4% | 14 / 4665 | 1 / 179502 |
| Archer native | cleaned 256 | 256×256 | 1 | `[0,0,0,0]` | 0 | 77.1% / 6.2% | 0 / 1225 | 0 / 13444 |
| Archer native | cleaned 48 | 48×48 | 1 | `[0,0,0,0]` | 0 | 70.3% / 20.4% | 0 / 181 | 0 / 504 |
| Archer magenta (`--edge-key`) | keyed raw | 1024×1024 | 1 | `[0,0,0,0]` | 0 | 82.0% / 2.6% | 1 / 4385 | 68 / 179855 |
| Archer magenta (`--edge-key`) | 256 | 256×256 | 1 | `[0,0,0,0]` | 0 | 77.2% / 6.0% | 1 / 1169 | 3 / 13412 |
| Archer magenta (`--edge-key`) | 48 | 48×48 | 1 | `[0,0,0,0]` | 0 | 70.2% / 20.4% | 0 / 171 | 0 / 494 |

### Findings & decision
- **The 2026-12-03 haze failure is gone:** All three native RGBA generations returned genuine `alpha == 0` backgrounds (`64–82%` zero alpha) with no grey wash or halo on dark (`#2a2f26`) or green (`#8c9b6e`) ground. Raw outputs still carried `border_max = 2..3` stray border pixels, which cleaned cleanly to `0` with `a < 4 -> 0`.
- **Thin features survived native RGBA better than `--edge-key`:** Visual inspection at 256 px and 48 px showed `archer-native` preserved the entire thin taut bowstring intact, whereas `--edge-key`'s `MinFilter(5)` pull-in erased the bowstring on `archer-magenta` while still leaving 68 magenta-leaning pixels in the raw keyed output (3 at 256 px). On the vehicle, `vehicle-native` stayed 1 connected component while `wonder.key_magenta` split `vehicle-magenta` into 2 components; the ~55–57 pale rim pixels on both 256 px vehicles were the lit cream stone disc rim itself, not background haze.
- **Default stays `#FF00FF` magenta:** Native RGBA did not strictly win every raw metric on both pieces (raw native needed `a < 4 -> 0` for `border_max = 2..3`, vehicle pale-rim counts tied on the cream base, and `legatum-sprites` still requires flat `#FF00FF` keyframes). Keep `#FF00FF` magenta as the default unit-art pipeline and do not change `legatum-art` or `tools/art/` rules yet.
