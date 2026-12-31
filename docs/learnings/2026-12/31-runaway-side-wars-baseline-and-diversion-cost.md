# 2026-12-31: Runaway side wars — baseline measurement and Increment 1 diversion cost (Refs #3937)

## Baseline on Limited Wars standard

Re-measuring current `master` (`cf57cc4420`, 240 six-player random-all-factions Hard FFA games, seeds `4590001..=4590240`, [52911670316](https://github.com/samcorcos/legatum/actions/runs/52911670316), [52911973976](https://github.com/samcorcos/legatum/actions/runs/52911973976), trace [52914883279](https://github.com/samcorcos/legatum/actions/runs/52914883279)) showed three findings:

1. **Why `#4153` was closed:** only `35/208` Alliance breakups prevented by `#4153` occurred after a public `coalition_target` appeared.
2. **Gap 1 (new side wars between `in_reach` rivals):** rivals still declared new side wars during `22.6%` of active `coalition_target` windows (`26.7%` of first-in-game episodes). Tracing `105` chosen declarations showed `96/105` (`91.4%`) were direct `Order::DeclareWar` (`92` Hard `routed_plan`, `4` Sparta follow-up), `83/105` (`79.0%`) happened when the leader sat at `6–8/10` VP with no Hold (where `#4382` returned `None`), `102/105` (`97.1%`) were declared by a rival not yet at War with the leader, and only `2/105` (`1.9%`) targeted an ally of the leader.
3. **Gap 2 (at War with leader, 0 deliberate unit attacks in 20 turns, `N = 387`):** `defending_home` `158` (`40.8%`), `late_or_brief_war` (`<= 3t`) `77` (`19.9%`), `no_path` `49` (`12.7%`), `able_but_idle` `40` (`10.3%`), `no_army` `28` (`7.2%`), `marching_in_transit` `19` (`4.9%`), `tied_down_elsewhere` `16` (`4.1%`).

## Paired results (both iterations)

### Iteration 1 (superseded after pre-PR review)
- **Commits:** Base `c776124473` vs Candidate `6d8238d958` (pre-`#4324` master; included a paper-war fallback and `teams_at_war => 100` reach shortcut, both later removed).
- **Seeds & runs:** `4591001..=4591240` (`240` paired 6p Hard FFA games, inclusive 21-turn window `[T0, T0+20]`; [ai-bench 52917667226](https://github.com/samcorcos/legatum/actions/runs/52917667226), [52917670826](https://github.com/samcorcos/legatum/actions/runs/52917670826), [52917674324](https://github.com/samcorcos/legatum/actions/runs/52917674324)).
- **Result:** first `coalition_target` episode new `in_reach` side wars fell `62/240 (25.8%) -> 41/240 (17.1%)` (`-21/+0`, McNemar `p = 9.54e-7`); any episode per game `85/240 -> 56/240` (`-31/+2`, `p = 1.31e-7`); all episodes `91/431 (21.1%) -> 59/433 (13.6%)` (paired linearized 95% CI `[-10.2, -4.8] pp`). First-episode `2+` attackers stayed `171/240 -> 171/240`, first target won anyway `118/240 -> 122/240` (`p = 0.454`).

### Iteration 2 (shipped design, simplified per pre-PR review)
- **Commits:** Base `2fe4f86271` (`origin/master` `203a7003e2` + `#4129` `34e18e7a0c`) vs Candidate `f81e99772e` (single diversion term `(200 + (prog.clamp(60, 95) - 60) * 6) * reach / 100` capped at `-410`, memoized strike-reach proxy `helper_reach_percent > 0 && can_strike_war_target`, no paper-war bonus, max-not-sum with `#4382`, direct alliance exemptions). The side-war patch itself is identical on `origin/master` (`12e6b21530`, which also landed unrelated commits such as `#4612` Settler movement).
- **Seeds & runs:** Fresh held-out `4592001..=4592240` (`240` paired 6p Hard FFA games, exact half-open 20-turn window `[T0, T0+20)` and 10-turn pre-war window `[T0, T0+10)`, `0` panics, `480/480` matched winners, completed turns, and direct war starts across ARM64 `ai-bench` and x86_64 observers, `240/240` onset parity, with `5/240` short windows `< T0 + 20` in both arms retained in the paired denominator; [ai-bench 52922947801](https://github.com/samcorcos/legatum/actions/runs/52922947801), [base observer 52922951825](https://github.com/samcorcos/legatum/actions/runs/52922951825), [cand observer 52922955328](https://github.com/samcorcos/legatum/actions/runs/52922955328), gap sensitivity [52923694239](https://github.com/samcorcos/legatum/actions/runs/52923694239) / [52923697536](https://github.com/samcorcos/legatum/actions/runs/52923697536)).

| Endpoint (1st `coalition_target` ep, frozen `in_reach` pairs) | Base (`2fe4f86271`) | Cand (`f81e99772e`) | Flips (McNemar) | Pairs / totals |
|---|---:|---:|---|---:|
| **Primary:** active turns `[T0, T0+20)` | 77/240 (32.1%) | 57/240 (23.8%) | `-20 / +0` (`p = 1.91e-6`) | `98 -> 67` (`-31`) |
| Observed decls where neither rival is allied to leader | 76/240 (31.7%) | 56/240 (23.3%) | `-20 / +0` (`p = 1.91e-6`) | `97 -> 66` (`-31`) |
| **All 20 turns `[T0, T0+20)`** (ignoring `active_before`) | 118/240 (49.2%) | 101/240 (42.1%) | `-17 / +0` (`p = 1.53e-5`) | `181 -> 154` (`-27`) |
| Gap turns only (`target != 1st ep target`) in `[T0, T0+20)` | 51/240 (21.2%) | 51/240 (21.2%) | `-5 / +5` (`p = 1.000`) | `85 -> 88` (`+3`) |
| — No-target gaps (`coalition_target == None`) in `[T0, T0+20)` | 40/240 (16.7%) | 41/240 (17.1%) | `-5 / +6` (`p = 1.000`) | `58 -> 63` (`+5`) |
| Gap pairs found at War on a later active turn in `[T0, T0+20)` | 3/240 (1.2%) | 5/240 (2.1%) | `-0 / +2` (`p = 0.500`) | `5 -> 7` (`+2`) |
| **Through game end:** games with any new `in_reach` pair `[T0, end]` | 196/240 (81.7%) | 185/240 (77.1%) | `-13 / +2` (`p = 7.39e-3`) | `615 -> 583` (`-32`) |
| After window: games with any new `in_reach` pair `[T0+20, end]` | 164/240 (68.3%) | 160/240 (66.7%) | `-9 / +5` (`p = 0.424`) | `521 -> 509` (`-12`) |
| Total `in_reach` `WarDeclared` events `[T0, end]` (incl. re-decl) | `1,078` | `1,015` | `-63` (`-0.263/g`, 95% CI `[-0.522, -0.003]`) | — |
| All distinct-target `coalition_target` episodes (`[T0, T0+20)`) | 118/456 (25.9%) | 82/452 (18.1%) | `-7.7 pp` (seed 95% CI `[-10.5, -5.0] pp`) | — |
| `2+` frozen `in_reach` deliberate attackers (`[T0, T0+20)`) | 175/240 (72.9%) | 178/240 (74.2%) | `-1 / +4` (`p = 0.375`) | `565 -> 577` |
| Frozen `in_reach` deliberate unit damage (`delib_dmg_20_ir`) | `481,297` | `487,265` | `+5,968` (`+1.2%`) | — |
| Newly allied `in_reach` pair co-occurrence (both attacked, any order) | 68/240 (28.3%) | 72/240 (30.0%) | `-2 / +6` (`p = 0.289`) | `85 -> 94` |
| 1st target won anyway | 103/240 (42.9%) | 102/240 (42.5%) | `-7 / +6` (`p = 1.000`) | — |

- Whole-game balance (`ai-bench.yml` `52922947801`, 240 games): zero significant faction win-rate shifts (largest exploratory delta Russia `-4.7 pp`, `+1/-6`, `p = 0.125`), mean completed turns (`games[].turns`) `277.63 -> 277.85`, mean `telemetry.diplomacy.declarations` (declaring teams) `29.87 -> 29.63`, and mean direct `war_starts` (`WarDeclared` events) `29.83 -> 29.59`.

## Limits

These results show a net reduction in discretionary side wars while a reachable runaway is public (`77 -> 57` of `240` games in `[T0, T0+20)` active turns; `118 -> 101` across all 20 turns; `196 -> 185` games and `615 -> 583` distinct pairs from `T0` to game end), rather than tracking individual wars delayed versus prevented (of the `20` games losing the primary event, `16` still had at least one eligible declaration by game end, with `70 -> 49` distinct pairs across those `20` games). This change **does not** make the runaway win less often (`103 -> 102`) and **does not** increase joint attacks significantly (`175 -> 178`). `#3937` remains open for Increment 2 (getting rivals to attack the runaway together).
