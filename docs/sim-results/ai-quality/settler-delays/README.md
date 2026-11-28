# Unfounded Settlers: two different failure signatures

Refs #465. In a rules-67 game played as the Mongols, long-lived rival Settlers did not all suffer the same problem. Byzantine Settlers repeatedly selected a site but waited; the Swiss and Celtic cases never selected a site during their traced lives. A universal “found sooner” timer would therefore be an unsupported fix.

This is a diagnosis report, not a behavior change or a claim of improved win rate. Raw recordings, game identifiers and player identity remain private.

## Verification and method

The existing `decision_audit` example replayed the 162 recorded turns separately with Byzantine, Swiss and Celtic seats selected and `--diff-only --settle-detail`. Every run had zero state-hash mismatches and zero strategic-order mismatches for the other AI seats (595, 590 and 572 checked seat-turns respectively). All 323 selected-unit rows below also have identical recorded and shadow orders. These are repeated views of one game, not three independent games.

The compatible executable was built at `320eb401`; the source inspected for this report is `6c5e57d3`. `civilians.rs`, `hard_defense.rs`, `analysis.rs` and `params.rs` have no changes between those commits. The diagnostics use each selected seat's own `PlayerView`. No alternative policy, counterfactual continuation or new instrumentation was run.

The trace counts include a unit's last pre-resolution appearance, which can be later than the longest detector flag. Thus the Byzantine trace spans T26–131 while the originally cited 105-turn delay flag was at T130.

## Results

Each count is a unit-turn. “Site / wait” means a `chosen Some(...)` trace followed by `SkipUnit`; “no site” means `chosen None`. “Early gate” includes retreat decisions made before site search.

| Faction / unit | Traced turns | Site / wait | Site / move | No site / wait | No site / move | Early gate / wait | Early gate / move |
|---|---|---:|---:|---:|---:|---:|---:|
| Byzantium #32 | 26–131 | 43 | 2 | 49 | 2 | 4 | 6 |
| Byzantium #41 | 37–135 | 12 | 1 | 76 | 0 | 2 | 8 |
| Switzerland #75 | 67–126 | 0 | 0 | 36 | 6 | 4 | 14 |
| Celts #127 | 94–151 | 0 | 0 | 52 | 0 | 1 | 5 |

No row in these four traces found a city. See `trace-summary.csv` for the selected-unit classification, without positions or raw orders.

### Byzantine selection did not become movement

At T40, #32 selects a site worth 124, but waits; #41 selects a different site worth 96 and also waits. At T60, #32 selects a fallback worth 62 and waits again. This is stronger evidence than age alone: the planner did identify worthwhile destinations, but did not execute a trip. It does **not** prove either destination had a safe executable route.

By T80 neither unit selects any destination. At T100, #32 selects a risk-priced site worth 21 and waits, while #41 again selects none. Both eventually switch to wartime retreat behavior. Byzantium remained at two cities through T118, so the failure was economically significant, but its contribution to losing is not isolated.

### Swiss and Celtic cases are not the same route symptom

Swiss #75 never selects a destination in its 60 traced turns. It mostly waits in or near home cities, then retreats during the war. At T120 its current tile is diagnosed as capturable that turn; movement then cannot be judged as pointless wandering merely because no city is founded.

Celtic #127 likewise never selects a destination in 58 turns. It waits at its home city through the sampled T95–140 positions, then retreats as the front approaches. This points toward candidate availability/valuation or producing a Settler without a usable destination, not evidence that a chosen destination was discarded by movement.

## Code boundary to investigate next

`civilians.rs::choose_site_scored` and `move_settler` answer different questions. The former scores candidate sites, with safety, risk and distance filters. The latter checks an executable route, including known terrain, wartime land, hazard maps, hostile/neutral occupancy and other civilians. When ordinary movement and a safe detour both fail, it may retreat toward home or emit `SkipUnit`. This mismatch in responsibilities is a concrete inspection boundary, **not yet the demonstrated root cause** of the Byzantine waits.

`settlement_timed_out` already exists, keyed to `created_turn` and `settle_patience`. Its nearby-route fallback still requires a safe route. Another age threshold is not justified by these traces. The earlier `found_here_value` failures also need care: “not a known legal site” at an existing city is expected, not evidence that no legal site exists elsewhere.

Next bounded work:

1. Trace ordinary-route rejection, detour rejection and first blocked step for Byzantine #32/#41 at T40 and #32 at T60. Record the specific own-view gate and whether an escort or another safe site could execute this turn.
2. For Swiss #75 around creation T67 and Celtic #127 around creation T94, inventory candidate rejection reasons and the production decision that made the Settler. Distinguish no legal/reachable site from a site whose risk/value loses.
3. Only then compare a targeted policy on private fixtures, useful cities founded, Settler survival and paired full-game outcomes. Keep visibility limits and held-out maps; a successful forced move alone is not an improvement.

## Reproduction

With an authorized private tape path and a rules-compatible build:

```sh
cargo build --release -p legatum-sim --example decision_audit
# Repeat for SEAT=5, 4 and 1 with separate output directories.
./target/release/examples/decision_audit --tape "$TAPE" --out "$OUT" \
  --seat "$SEAT" --diff-only --settle-detail
```

Inspect `fidelity.json` before using results. Select unit IDs 32/41 for seat 5, 75 for seat 4 and 127 for seat 1 from `settle.jsonl`. Group by whether notes include `chosen Some`, `chosen None` or neither, then by the final order's `SkipUnit` prefix. Compare recorded (`his`, a generic audit field name) and shadow (`hard`) arrays exactly. These rows contain no human-seat decisions.

No raw tape, state, positions or personal attribution is required in the public report. The private trace bundle is retained by the analysis execution. This report does not close #465: a safe useful alternative and its measured outcome remain to be established.
