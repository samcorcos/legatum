# Unused version-navigation test hooks (2026-11-29)

- `platform/versions.ts` exports `resetPageLaunch` and `setNavigate` as test hooks, but a whole-repository reference audit finds only their declarations. Existing tests call `readLaunch` directly; consumers use named imports, not a dynamic export registry.
- Remove those unconsumed injection APIs and make `navigate` immutable. Keep the launch cache, navigation behavior and existing tests intact; this is a bounded deletion under #542, not a change to saved-game compatibility.
