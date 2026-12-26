# Hard AI Wartime Settler Paralysis — Ellipse Back-Lobe & Path-Based Interception (2026-12-26)

## Diagnosis

Tracing Hard AI wartime Settler turns (`ScriptedBrain::settler_diagnosis` + `orders_with_decision_trace`) isolated two geometric defects in `crates/ai/src/civilians.rs` that froze Hard Settlers indefinitely inside safe rear cities whenever an empire fought an active war:

1. **`settler_trip_risk` triangle-inequality back-lobe (`crates/ai/src/civilians.rs`):**
   - The bounding ellipse `pos.distance(from) + pos.distance(to) <= from.distance(to) + 2 * reach` is identically `true` for **every** destination `to` on the map whenever an enemy stands within `reach` (`max_moves.max(range) + 2`, i.e., `4` for infantry/ranged, `6` for cavalry) of `from` — even when the Settler walks strictly **away** from the front into safe rear territory.
   - Because `choose_site_scored` rejects every preferred site with `legacy_risk >= settler_risk_avoid (100)` and disables the `risky` fallback while `at_war == true`, a single enemy behind a front city poisoned 100% of legal sites (`chosen = None -> SkipUnit`). Even when `timeout_best` selected a safe rear site, `guard_exposed_settlers_duel` saw `settler_trip_risk >= 40` and overwrote the move with `keep_settler_home -> SkipUnit`.
   - A naive straight-line fix (`hex_line_step` with `(step + 1) / 2`) misses two real hazards: (a) enemies beside curved detours around water, mountains, or `settler_danger`, and (b) threats on rough ground (Hills, Forest, unbridged rivers) where a Settler moves 1 hex/turn instead of 2.

2. **`snipe_fog_risk` non-fog distance & unseen unrelated 3rd-party wars (`crates/ai/src/civilians.rs`):**
   - `near_route` checked `SNIPE_FOG_RANGE (12)` against **every** step on the route (including completely visible home cities like `from`) rather than only steps that actually have an unseen tile within 2 hexes (`fog_steps`).
   - During mid/late-game wars, an unseen peaceful 3rd party fighting an unrelated war elsewhere on the map kept `recent_surprise_war` active (`90 >= settler_risk_escort`), freezing rear Settlers inside cities while the army fought the active war.
   - Ablation on recorded early-war replays (`rome-1`, 128 paired runs across salts `0..127`) showed that dropping the unseen-rival fog guard for small early empires (`< 4` cities) caused an `-18 pp` early-war counter regression (`67.2% -> 50.0%` on salts `0..63`, `73.4% -> 54.7%` on salts `64..127`), whereas keeping it for `< 4`-city empires while keeping nearby known/remembered peaceful neighbors protected at **all** empire sizes restored `rome-1` to `+3.1 pp` (`67.2% -> 70.3%`) / `+0.0 pp` (`73.4% -> 73.4%`).

## Change (`crates/ai/src/civilians.rs`, `crates/ai/src/hard_defense.rs`)

- **Path-based `settler_trip_risk_along_path` with real `can_step` turn counting:**
  - `settler_route` checks the engine's own `view.movement_path(me, Settler, from, to)` first (accounting for embarked Coast shortcuts and unbridged river crossing costs) when `!danger_nearby` and every step satisfies `settler_safe_tile`; otherwise it falls back to a safe detour path (`find_path_by_step` with `settler_step_cost`) and signals `move_settler` to emit `Order::MoveUnitPath` (`stop_on_block: true`), so the path scored in site choice matches the path the engine actually walks.
  - `settler_path_steps` walks the path step-by-step tracking remaining MP per turn with `can_step` and `settler_step_cost` (terrain, roads, embarked Coast, and unbridged `RIVER_CROSSING_MOVE_COST`), adding one extra enemy turn on the final tile `to` because `FoundCity` resolves after movement.
  - In `choose_site_scored` (`settler_trip_risk`), the fast `near_ellipse` pre-filter stays in place (matching `master`); only when `near_ellipse` hits an at-war enemy (or remembered at-war threat) is `settler_route` computed lazily once per `(from, to)` call, falling back conservatively to the ellipse if no safe path exists. Remaining limit: because site choice (and any `MoveUnit` lacking a known engine path) applies `near_ellipse` first, an at-war enemy beside a very wide detour outside the straight-line ellipse is not checked during site choice until the Settler emits its detour order.
  - In `guard_exposed_settlers_duel`, both `Order::MoveUnitPath`'s path and `Order::MoveUnit`'s `view.movement_path(me, s.kind, s.pos, to)` are passed directly to `settler_trip_risk_along_path` (checking interception along the full executed path without restricting to the straight-line ellipse).
  - Conservative ellipse checks remain unchanged for peaceful rivals, barbarians, and barbarian camps.
- **`snipe_fog_risk` geometric visibility & nearby-neighbor protection:**
  - Measures `SNIPE_FOG_RANGE` only from `fog_steps` (steps with an unseen tile within 2 hexes).
  - Checks `v.cities`, `v.units`, and unexpired fogged `v.observed_threats` (`THREAT_MEMORY_TURNS`) so any peaceful neighbor with a known city, visible unit, or remembered sighting within `SNIPE_FOG_RANGE` of a foggy step stays protected during war at **all** empire sizes.
  - For established wartime empires (`4+` cities), drops only the purely speculative never-seen 3rd party fighting an unrelated war elsewhere unless it is in `settler_snipers`; small early empires (`< 4` cities) and peacetime keep the full early-game unseen-rusher fog guard.
- Zero `crates/core` edits; Easy and Normal are unchanged.

## Verification

- **Paired Settler captures (safety check, base `886a201da` vs `842240e76`):** no sign of increased Settler captures (not a proven reduction, as candidate games were also ~3% shorter):
  - 32-game 6p Hard FFA (`--random-all-factions`, seeds `90001..90032`, `0/0` panics, avg turns `266.3 -> 258.6`): Settler captures `130/32 (4.062/game, max 11) -> 117/32 (3.656/game, max 12)` (`14` seeds fewer / `11` more / `7` tied).
  - 16-game Proxy-vs-Hard (`seeds 1..16`, `0/0` panics): Settler captures `58/16 (3.625/game) -> 57/16 (3.562/game)`.
- **Unified 3-part `tools/sim/human_bench.py run --mode all` (`master-886a201da` vs `842240e76`):** **`Gate: PASS`** (note replay counter deltas `hybrid -4.7 pp`, `storm -3.5 pp`, both within gate bounds):
  - `proxy`: Hard stop `16/16 -> 16/16` (`+0.0 pp`, `p = 1.0000`, `0/0` panics), Proxy survival `4/16 (25.0%) -> 3/16 (18.8%)` (`-6.2 pp`).
  - `checkpoints`: `127/224 (56.7%) -> 127/224 (56.7%)` (`+0.0 pp`, `+0/-0` flips, `p = 1.0000`, `held_out 32/48 -> 32/48`, `defense 100.0% -> 100.0%`).
  - `replay` (`256` runs/mode): `hybrid conquest 0.0 -> 0.0`, `hybrid counter 41.4% -> 36.7% (-4.7 pp, -10.0 to +0.6)`, `race cities 4.7 -> 4.6 (-0.1)`, `storm conquest 57.8% -> 57.4% (-0.4 pp)`, `storm counter 37.5% -> 34.0% (-3.5 pp)`; `held_out` (`rome-3`) `hybrid counter 1.6% -> 4.7% (+3.1 pp)`, `race cities 5.8 -> 5.8 (+0.0)`.
- **Tests & Pins:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, all `1,130` `legatum-ai` unit tests + integration tests (including new detour, rough-ground/river, embarked-Coast shortcut, river-diverted `movement_path`, mounted, remembered-threat, nearby-neighbor fog, and open-ground + coastal fallback tests), `hard_vs_human` (`plain_hard_rivals_are_the_default_benchmark`: `vp_t100` `1 -> 0`, `2/3/2` cities, no win), `12/12` `determinism` pins, `1/1` `settler_scenarios_parity`, and Easy/Normal `default_ai_tapes_are_pinned` pass unchanged. Hard-only `scripted_hard_city_fire_tape` in `crates/sim/tests/pins.json` refreshed (`6627864493421328703 -> 12269406374884066378`).
- **2,048-game paired `ai-bench.yml`:** dispatched on GitHub Actions pinned against exact merged `origin/master` (`ddaa4d2587bcff639635cfcfaec36895657712b2`, `k=0,jt,vf,wp`, `random_all_factions=true`, `shards=16`, `games_per_shard=128`, `seed_start=90001`; tracked on PR #3285).
