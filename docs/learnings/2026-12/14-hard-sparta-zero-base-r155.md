# Hard Sparta Zero-Base Replacement Table (Rules 155, Refs #1866, #1160)

## Context & Diagnosis

During the all-13-faction zero-base audit (`#1866`), Hard Sparta carried **30 legacy `BUILTIN_FACTION_DECISIONS` overrides** layered underneath **21 Hard-only entries** — where **16 of the 21 Hard entries** existed solely to undo legacy overrides back to `DecisionParams::default()`.

## Experiments

We tested three behavior-changing zero-base variants against `c3c74dbf4` on 6-player FFA (`ai-bench.yml`):
- **v1** (drop tactical campaign genes + add Settler expansion): `85/512 (16.6%) -> 69/512 (13.5%)` (`-3.1 pp`, run `49330563631`) — rejected; Settlers cost +50% for Sparta and dropping `infantry_bonus`/`war_shrine_drive`/campaign staging hurt conquest.
- **v2** (keep tactical genes, replace `second_front_temperament=25` with `-50`, add `walls_near_enemy_bonus=150` + `storm_forecast=2`): `+0.2 pp` on 512g screen (`49335702436`), but `173/1,024 (16.9%) -> 164/1,024 (16.0%)` (`-0.9 pp`, `VP Share Δ -0.12 pp`) on untouched 1,024g held-out (`49339135072`) — rejected.
- **v3** (drop Walls/2nd-front drag, set `second_front_temperament=0`, add `war_siege=150`): `+0.6 pp` on 512g screen (`49344630286`), but `185/1,024 (18.1%) -> 180/1,024 (17.6%)` (`-0.5 pp`, `VP Share Δ -0.01 pp`) on untouched 1,024g held-out (`49347681442`) — rejected.

## Change

- Replaced Hard Sparta's 30 legacy + 21 Hard layered overrides with a clean, **100% behavior-preserving** 19-entry `BUILTIN_HARD_SPARTA_DECISIONS` replacement table in `crates/ai/src/params.rs`, eliminating all 16 undo-to-default entries while keeping Easy and Normal Sparta bit-identical on `BUILTIN_FACTION_DECISIONS`.
- Zero `crates/core` edits; strictly net-negative lines in `crates/ai/`; zero tape-pin changes; guaranteed 0.0 pp regression against the already-strong 18.1% Hard Sparta baseline.
