# A drawn game hangs a runner that loops on the winner; Scout recon gene measured (#524)

2026-12-03, rules 85, commit `c92c4d4c5` (master `041ab586a` plus the runner fix).

**Bug.** `scoring::finish` sets `finished = true` and leaves `winner` as `None` for a draw, and `resolve_turn` returns a finished game unchanged. A runner that loops `while state.winner.is_none() && state.turn < max_turns` therefore never ends on a drawn game. `scout_sentry`, `trailing_science` and `byz_capital` did this. Public reproduction: `scout_sentry --arm on:scout_recon_before_passive_sentry=1 --games 1 --seed 52532` (a draw on turn 209). Loop on `!state.finished`, and report `finished` from `state.finished`, not from the winner. Draws are rare (1 of 1,200 games here), which is why earlier runs of the same runner ended.

**Measurement.** `scout_recon_before_passive_sentry` on against off, 300 public and 300 held-out paired seeds: `docs/sim-results/ai-quality/scout-recon-sentry/`. With the gene on, Scouts skip less and the seat knows more of the map and more rival cities through turn 120 in both ranges. Cities taken and the number of rivals with any known city do not move. Wins are 49 to 53 on public seeds and 45 to 34 on held-out seeds (the held-out interval excludes zero). The gene stays `0`.
