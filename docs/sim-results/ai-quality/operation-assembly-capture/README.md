# Assembly capture candidate preparation

Follow-up to #472 and the diagnosis in #470. This branch does not change shipped
AI behavior or defaults. It records preparation for a narrowly scoped candidate;
it does not claim improved win rate.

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

## Coordination dependency

The required gene belongs in `crates/ai/src/params.rs`, currently owned by active
PR #438. Under the file-collision rule, this preparation does not edit that file
or ship an ungated policy. Resume after that ownership is released, recheck
master, add the gene, and apply the locally tested candidate. This is an agent
coordination dependency, not a request for a maintainer decision.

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

## Executed local check

An isolated candidate against base `aa6bf22b` passed the constructed positive
case and nine negative cases in a single Rust test. The release command was
`cargo test -p legatum-ai --release assembly_capture -- --nocapture` with a
separate target directory. The remaining tests were filtered out; this is not a
full-suite result. The candidate patch and test source are saved in the execution
workspace for handoff, outside Git, and production source was restored before
this documentation commit. There is no candidate implementation in this PR.

The baseline failure is established by the source-level assembly gate and the
recorded-game reproduction in #470; a separate baseline build of this synthetic
test was not run. Neither paired full-game evaluation nor the hill-climb gate has
run for this candidate. Next work must add and test the disabled/enabled gene
arms, retain the synthetic tests in code, validate the resulting order in an
engine position, and measure longer-term outcomes before proposing a default.
