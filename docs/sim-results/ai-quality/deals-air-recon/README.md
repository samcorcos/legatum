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
turn count and final VP; inspect one recorded game per candidate arm for actual
recon/deal order usage. This is an initial functionality/regression screen, not an
AI-strength gate or proof of non-regression. All seats use each arm's policy, so a
changed winner is not a candidate win-rate improvement. The private designer-seat
hill-climb fixtures are unavailable here; that gate remains unmeasured.

Results pending.
