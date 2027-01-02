# AI Industry, Barbarian Camps, and Adaptation, 2 January 2027

For [#5405](https://github.com/samcorcos/legatum/issues/5405), the AI, at every level, now:

- Scores the empire's first two `Factory` and `MunitionsWorks` builds on military and technology unlock value and lifts the food-surplus zeroing gate on `Factory` while owning fewer than two.
- Suppresses redundant `Forge` builds and Forge-driven raw `Iron` buying when `Steel > 80` or when `AztecsNoHorses` holds no `Factory`, while keeping `Forge` priority and `Iron` demand intact for a needed second `Factory` prerequisite and for Germany's pending Ruhr Foundries goal.
- Holds back `Niter` and `Munitions` needed by `era_lag >= 2` unit upgrades (and a missing first `MunitionsWorks`) while allowing surplus above that reserve to sell, and allows direct finished `Munitions` market purchases up to 20 when `Iron` is scarce/expensive or no `MunitionsWorks` stands yet.
- Lets a single strong combat unit clear a guarded barbarian camp, stages safely around non-leaving camp guards, coordinates multi-unit attacks once enough units reach the camp together (with `too_risky` and `melee_reply_pays` checks), and dispatches fog-legal recon toward unexplored barbarian raid sectors.
- Avoids founding cities beside active raiding camps without blocking dormant camps, gates Settler training on at least one reachable valid founding site, and adds a 15-turn dwell window to `DefendedExpand <-> Balanced` transitions.

## Verification

Verified with focused unit tests, full `legatum-ai` unit and integration tests, workspace `cargo clippy --all-targets -- -D warnings`, `cargo fmt --all --check`, and `tools/gates/check.py --checks-only`.

No full paired census benchmark has been run for this change yet, so these checks confirm the targeted planner behaviors and regressions only and do not yet establish an empire-wide win-rate or census delta.
