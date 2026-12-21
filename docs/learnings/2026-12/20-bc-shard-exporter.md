# Hard AI -> `.lbc` v2 Behavior Cloning Shard Exporter (#2309)

**Date:** 2026-12-20
**Issue / PR:** Refs #2309 / PR #2324 (`gemini/bc-shard-exporter`)
**Scope:** Offline research tooling only (`crates/sim/examples/export_bc_shards.rs`, `crates/sim/Cargo.toml`, `tools/rl/README.md`). Zero changes to `crates/core`, `crates/ai`, `crates/rl`, or shipped app code.

## Overview
`export_bc_shards` runs deterministic 6-player all-Hard AI self-play games in parallel via Rayon and writes `SCHEMA_VERSION = 2` (`LBC2`) binary shards byte-for-byte compatible with `tools/rl/train_bc.py::read_lbc_shard`:

- **Observations & Masks:** Strictly fog-filtered `[32, 48, 32]` spatial + `[192]` global `f32` tensors via `legatum_rl::encode_observation`, paired with exact legality masks (`research [50]`, `economy [16, 8]`, `diplomacy [7, 4]`, `tactics [32, 10]`) via `legatum_rl::compute_action_masks`.
- **Targets & Labels:** Maps each living seat's Hard AI `Vec<Order>` into the 56-slot macro action space while strictly enforcing mask legality (falling back to no-op/0 for active slots, `-1` for inactive slots or when no legal research applies). Records `game_id` (`seed` as `u64`) for leak-free `game_id`-grouped train/val splits and `win_label` (`1.0` win, `0.0` loss, `0.5` draw or unfinished game such as hitting `--max-turns`).

## Memory & Streaming Shards
Each transition sample occupies ~196 KB uncompressed (`32 * 48 * 32 * 4` spatial bytes + `192 * 4` global bytes + masks + targets + labels). Accumulating 200 full 6-player games in RAM would require ~70 GB.

To keep peak RAM bounded:
1. Seeds run in deterministic Rayon batches of `threads` games (preserving exact seed order).
2. `ShardSink` flushes complete shards to disk as soon as the buffer reaches `--shard-size` (default `2048`, ~400 MB uncompressed per shard) and clears the buffer.
3. `write_lbc_shard` streams fields directly through a buffered `ZlibEncoder` into the output file with no second in-memory payload copy.
4. Single-shard exports write directly to `--out PATH`; multi-shard exports write numbered `stem_000.lbc`, `stem_001.lbc`, ... files. A single game may span adjacent shard files, which `tools/rl/train_bc.py` handles cleanly when concatenating `--data-dir` and splitting strictly by `game_id`.

## Mapped vs. Dropped Label Stats
Every export prints an explicit `orders: mapped=X dropped=Y (Z% mapped)` tally so label loss from unmapped order variants (e.g., `DisbandUnit`, `Pillage`, `UpgradeUnit`, `PromoteUnit`, `SetCampaign`, non-Peace treaties, or slots past `MAX_CITIES=16` / `MAX_UNITS=32`) is always visible.

On a 2-game, 40-turn 6-player Hard verification run (`--games 2 --seed 7000001 --max-turns 40`):
- **480 samples** across 2 games (`game_id`s `7000001`, `7000002`), `240` train / `240` val under `train_bc.split_indices_by_game_id`.
- **Orders:** `mapped=1732`, `dropped=19` (**`98.9%` mapped**), with `480/480` samples verified 100% mask-legal across all four heads.
- **Sharding:** Verified both single-shard (`--shard-size 2048` -> 1 file, 480 samples) and multi-shard (`--shard-size 200` -> 3 files: 200, 200, 80 samples) loads via `tools/rl/train_bc.py::read_lbc_shard`.
