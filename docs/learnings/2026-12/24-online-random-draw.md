# Online rooms drew Random from the first nine peoples

2026-12-24, issue #2131 (found in the reviews of #3005).

- `Room::setup` (`crates/wasm/src/host/staging.rs`) kept its own Random: the first nine factions, rotated by the seed. Egypt and Rome never came up online, although only Beta peoples are meant to sit out. The host's lobby colours Random seats from the shared draw (`resolveFactions`), so those colours were wrong too.
- The nine-faction pool is right in `GameSetup::standard`, `all_ai` and the simulator, where seeded tapes pin the roster. No recorded tape depends on a room's draw: its game stores the setup it was started with.
- The room now uses `faction_choice_index` and `BETA` from `legatum_client::lobby`, and a test compares its roster with `lobby::build_setup` for the same seats. When a people leaves Beta, change `BETA`, `beta` in `factionSheets.ts`, and `AI_POOL_EXCLUDES` in `crates/native/src/session.rs`.
