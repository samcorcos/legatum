# Deals parity and idle aircraft reconnaissance

Issue #449 adds opt-in simulator `--deals` (the live web lobby enables deals) and
uses idle aircraft to scout fog near remembered enemy cities at War. Existing strike,
upgrade and useful rebase choices retain priority. Reconning fighters still intercept
under the existing core rules; no rule or save format changes.

## Predeclared initial screen

Eight paired seeds, 44901–44908, six Hard scripted AI seats, small map, no explicit
turn limit, safety cap 700. The natural rules end games by turn 500. Three arms:

- baseline: master `320eb4013449036d91f21d0871223370db1a493a`, deals disabled;
- recon: implementation `ce1b5add8`, deals disabled;
- recon + deals: same implementation with `--deals`.

Compare baseline/recon to isolate reconnaissance, then recon/recon+deals to measure
simulator feature parity without confounding a different recon policy. Same seed,
map size, factions, difficulty and thread count per pair. Report completion, winner,
turn count and final VP; inspect the recorded order tapes for recon/deal order submissions. This is an initial functionality/regression screen, not an
AI-strength gate or proof of non-regression. All seats use each arm's policy, so a
changed winner is not a candidate win-rate improvement. The private designer-seat
hill-climb fixtures are unavailable here; that gate remains unmeasured.

## Results

All 24 games finished naturally, with no panics or safety-cap stops. Every arm's eight
setups used the same seed/map/faction assignments. `paired-screen.json.gz` contains the
24 per-game outcomes, final player VP/cities/Gold, submitted-order counts and local
tape SHA-256 values. Submitted orders are not proof that every proposal was accepted
or every transfer executed.

| Arm | Mean turns | VP / capital wins | Recon orders | Air strikes | Gold-bearing proposals | Open Borders proposals | Gold gifts |
| --- | ---: | --- | ---: | ---: | ---: | ---: | ---: |
| Baseline | 274.25 | 8 / 0 | 0 | 173 | 0 | 0 | 0 |
| Recon | 273.875 | 7 / 1 | 187 | 80 | 0 | 0 | 0 |
| Recon + deals | 281.0 | 5 / 3 | 306 | 115 | 244 | 245 | 298 |

Baseline versus recon kept the same winner in all eight pairs. Only seeds 44904
(454 → 462 turns) and 44906 (307 → 296) changed completion turn. **Air strikes fell
from 173 to 80**, an unresolved behavioral concern for review. Tests prove that the
fallback does not replace a strike already chosen for the same view; they do not
explain this full-game decline or establish that the changed trajectories are good.
Identical winners in eight all-AI pairs cannot establish non-regression.

A bounded tape comparison localizes the decline: seed 44904 accounts for 171 → 80
strikes, and 44906 for 2 → 0; all other seeds have zero in both arms. The first recon
orders occur at T305 (44904) and T234 (44906). Removing only recon orders leaves all
other submitted orders identical through T308 and T234 respectively; other orders
first diverge at T309 and T235. Seed 44907 adds 50 recons with no strikes in either
arm and an unchanged finish. This narrows the next causal audit to those two changed
trajectories; it does not establish why the later strike opportunities changed or
whether they were useful.

Recon versus recon + deals changed the winner in five of eight pairs. The large
behavioral difference and submitted deal orders confirm that deals-disabled sims
are not a substitute for the live deals-enabled lobby. This sample does not establish
that the deal policy is exploit-free or stronger, and it is not an acceptance gate.

## Reproduce

Build each named revision with `cargo build --release -p legatum-sim --bin legatum-sim`
using separate worktrees and target directories, then run:

```sh
legatum-sim --games 8 --seed 44901 --players 6 --map-size small \
  --difficulty hard --threads 2 --safety-cap 700 --label ARM \
  --out-dir RESULTS/ARM --tape-out RESULTS/ARM/tapes
```

Add `--deals` only for the third arm. Baseline executable SHA-256:
`56c51aec71192219fce8b4f9e6f9082b2a56890c0306c74a50407014352ae6cb`.
Candidate executable SHA-256:
`7c0c33365371b8d1b5617b88ee8ff250b167b73de71dd219cdd68fa7d5f9801e`.
The candidate implementation is `ce1b5add84763eb679d4e903fdc2e35f8c359bc7`;
`65684f53` adds only this predeclared measurement brief. Retain/rebuild the full
order tapes from these seeds when diagnosing the strike decline; the compact artifact
is not a substitute for trajectory inspection.

## Validation and remaining gate

- 20 AI air tests passed (four new recon tests plus 16 existing cases).
- 10 core air/recon tests passed, including next-turn-only reveal, next-turn strike,
  allied sight, one-order exclusivity and reconning fighter interception.
- Three existing deals-policy tests passed.
- Both simulator CLI/setup checks passed: `--deals` parsing/replay conflict and exact setup parity.
- Formatting and static hygiene/public-claims/engine-invariants checks passed.

**Do not merge this default AI behavior yet.** The required designer-seat gate in
`tools/hill-climb/README.md` needs 96 paired hybrid salts per cell, no late-cell
regression, and the quiet guardrail. Its private recorded fixtures remain unavailable
(the existing dependency is tracked in #386/#370). Keep the implementation in Draft;
resume with those fixtures, diagnose the air-strike decline, run the required gate
against current master and obtain independent review. This report requests no new
human decision and makes no balance-acceptance claim.

Written by ChatGPT (OpenAI; agent: chatgpt).
