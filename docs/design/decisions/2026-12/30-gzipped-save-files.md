# 2026-12-30 — Keep JSON inside saves, export gzipped `.legatum` files (#4139)

Exported save files now use gzipped JSON named `legatum-turn-<N>.legatum` (falling back to plain `legatum-turn-<N>.legatum.json` only when `CompressionStream` is unavailable). Loading sniffs the gzip magic bytes (`0x1f 0x8b`) so both new `.legatum` exports and older plain `.legatum.json` / `.json` files open transparently, with a streaming 64 MiB limit enforced on unpacked bytes.

Keep JSON as the internal save format rather than switching to a binary codec. Gzip already cuts save size 15–25× while keeping saves inspectable with `gunzip`, preserving plain-JS envelope inspection for multi-version routing (`versions.ts`) and crash recovery (`CrashScreen.tsx`), and avoiding breakage with the ~520 `skip_serializing_if` attributes across `crates/core` and `crates/wasm` that rule out positional binary formats (`postcard`/`bincode`). MessagePack or CBOR would only save another 6–16% after gzip, and no encoding changes Legatum's `RULES_VERSION` no-migration policy.

This change touches only file export/import (`app/src/platform/files.ts`) and requires no `RULES_VERSION` bump. Direct "open file to play" OS/PWA associations, shareable save links, and any release-WASM serialization profiling remain deferred unless needed later.
