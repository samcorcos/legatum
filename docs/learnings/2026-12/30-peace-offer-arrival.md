## 2026-12-30: Test Peace replies with offers sent through turn resolution

- `resolve_boundary` stamps a proposal with the turn that is about to start. When the AI first sees it, its creation turn is the current turn. A live price probe uses that same turn, so distinguish it by the absence of a known proposer. The old #2239 tests used the submission turn and missed this difference.
- Core replaces a visible unit's old position and forgets a sighting when the old tile is visibly empty. Keep the IDs of military units visible near home alongside the previous front state. Count each unit once when answering the matching offer.
- The current ten-turn planning horizon equals the truce length. Redeclaration risk is therefore zero in this check. Test pressure directly, including a retreat in sight and one into fog. A test that checks only the final answer can pass even if the AI forgot every threat.
