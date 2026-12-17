# A display-only field on an Event needs no RULES_VERSION bump, but moves wasm snapshots (2026-12-17, #2160)

- `Event` values are not part of a save (`GameState` holds none; `crates/wasm/src/json.rs` saves only the state), so adding a report-only field such as `SpartaKillHeal::healer_kinds` is not a rules or save-shape change. Give it `#[serde(default, skip_serializing_if = "Vec::is_empty")]` and make the TypeScript field optional, so an older report still formats.
- It does change the JSON the engine emits: the app's wasm snapshot tests (`app/src/test/__snapshots__/sparta.wasm.test.ts.snap`, `cityStrike.wasm.test.ts.snap`) fail until refreshed with `npx vitest run <file> -u` against a freshly built `app/src/wasm-pkg`.
