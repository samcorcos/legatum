## 2026-12-04: check aircraft ownership before air-order messages and claims

- **Cause:** Air validation distinguished missing aircraft from rival aircraft and named rival land-unit types; ranged and raze-evacuation claims were shared by aircraft id across players.
- **Evidence:** Ranged orders resolve in player-id order, so a lower-id rival's order naming an owner's aircraft claimed it first and the owner's order was dropped. The raze-evacuation handled set seeded that same shared set, so a rival's order on an evacuated aircraft was skipped silently instead of refused like any other rival id.
- **Change:** Use one refusal for missing and unowned aircraft, show land-unit types only for the ordering player, and key both claim sets by `(PlayerId, UnitId)`. Because the owner’s previously suppressed order can now resolve, bump rules 92 to 93. No sim pins or scenario hashes moved; the AI does not order aircraft it does not own.
