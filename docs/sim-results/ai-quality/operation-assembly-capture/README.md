# Assembly capture candidate preparation

Follow-up to #472 and the diagnosis in #470. The candidate is implemented behind the default-off
`operation_assembly_capture` gene. Shipped defaults are unchanged; no improved
win rate is claimed.

## Candidate scope

Before holding an assembling operation's units, use at most one adjacent,
unreleased melee-capable land military unit to occupy the operation's own target
when the AI is already at war and the city is visibly empty and at zero HP.
Require a visible target tile, a known path achievable this turn, and the existing
melee risk check. Keep the operation in Assemble and continue ordinary orders for
the other units. Do not declare war early, release home-defense units back to the
operation, or launch a general assault.

The implementation must be behind a new off-by-default
`operation_assembly_capture` decision gene. Existing `operations` and
`runaway_coalition` switches must retain their meanings. No new game rule is needed.

## Implementation

The original preparation waited for #438's `params.rs` ownership. That change
and #496 have merged. `operation.rs::execute_operation` now checks the opt-in
gene before the ordinary assembly hold. It issues at most one capture order,
using the existing known-path/reach and melee-risk checks, and leaves the phase
and the other units' assembly orders alone. It checks the target still belongs
to the operation's enemy team and rejects any military occupant, including a
friendly one. Occupation-lock targets are excluded when Rome recruit substitution
is active or the selected unit is Colonia-reserved: the ordinary order guards can
otherwise substitute a unit outside the operation, including a released home
defender. A regression demonstrates that substitution and prevents the shortcut
from invoking it. Existing operation activation and home-defense releases remain
in force.

## Validation plan

Use a constructed 40-by-20 plains view, own city and three Spearmen, with one
Spearman next to an enemy zero-HP city and the other two far away. An operation
with a future assembly deadline remains in Assemble. No private recording is
needed for this regression.

Test both gene arms: disabled retains the hold, enabled emits one legal capture
order without changing phase. Negative cases retain ordinary assembly for an
occupied or positive-HP target, a remembered city or unseen tile, an immobile or
distant unit, peace, a ranged-only unit, and a unit released to defend home.

After the synthetic check, run targeted private continuations and paired
full-game evaluation. Before any default change, complete the designer-seat
hill-climb gate documented in `tools/hill-climb/README.md`; a one-turn capture or
synthetic test cannot substitute for those results.

## Evidence and limits

The original preparation against `aa6bf22b` tested an unshipped candidate on a
synthetic positive case and nine negative cases. The implementation now retains
those cases, compares enabled and disabled gene arms, checks that other roster
units retain their assembly moves, verifies the gene does not itself enable
operations, and exercises an already-enabled coalition operation. A separate
engine test reconstructs a synthetic state, projects its real PlayerView,
validates the emitted orders and resolves capture through `legatum-core`.

The checks above are synthetic correctness evidence, not campaign-outcome evidence.
Targeted private continuations and the 96-paired-run hill-climb gate have not run.
Keep the gene off by default pending those gates. Raw recordings and state fixtures
are not committed.

## Paired full-game measurement (rules 69)

[results.md](results.md) reports 1,200 paired all-AI games (600 discovery seeds and
600 held-out seeds), each played with the gene off and on. With the gene off, the
capture was available in 59 of 1,200 games (4.9%, 95% CI 3.8% to 6.3%). With it on,
50 pairs ended differently, and the seat first offered a capture ended with more
cities in 18 pairs, fewer in 21 and the same in 20. Every paired interval for that
seat's final cities and VP includes 0. No improvement or regression is shown, and a
96-pair run would offer the capture in about 5 pairs. The measurement used every
seat on the candidate, not the designer-seat gate, and covers rules version 69 only.
