# Runaway joint-attack headroom and why Increment 2 stopped without code

**Date:** 2026-12-31  
**Context:** Follow-up to the side-war diversion fix (#4648, `6beee8f757`) under #3937 (Limited Wars standard, 6-player random all-factions Hard FFA).  
**Status:** Stopped without code; #3937 stays open for the maintainer.

## Takeaway

Check same-turn headroom and statistical power before writing an AI follow-up. On current master plus #4648 (`6beee8f757`), **73.3% (176/240)** of first runaway episodes already have two or more frozen in-reach rivals making deliberate unit attacks on the runaway within 20 turns. The remaining 26.7% (64/240) splits across eight small causes, and **80.0% (56/70)** of at-War non-attackers with combat units were right to wait or lacked a reachable target. No single safe AI-only lever had enough headroom for a detectable gain on either joint attacks or stopping the runaway.

## What we tried and why the force-check split was withdrawn

An initial Increment 2 prototype (`0642a74401`) divided `unseen_share` and `prospective` emergency purchases in `reachable_war_force_by` equally across active fronts. Pre-results review identified three design flaws:

1. `reachable_war_force_by` is shared across `Contain`, `Campaign`, alliance/bloc valuation, join bonuses, and second-front operations, changing diplomacy before any public coalition target exists.
2. Dividing local emergency purchases and counting any damaged unit near the sole city let a 1-HP token at the same city trigger a full front split.
3. The earlier diagnostic summarized modal blockers across turns rather than same-turn gating, overstating how many games `no_force` alone blocked.

We cancelled its benchmark runs (`52926216385`, `52926220223`, `52926223730`) before reading any results, retired seeds `4593001..=4593480`, deleted the prototype branch, and measured exact same-turn headroom before designing a narrower replacement.

## Exact same-turn headroom (`4590001..=4590240`, `N = 240`, `6beee8f757`)

Read-only `sim-example.yml` run `52927662080` recorded first-episode outcomes over half-open `[T0, T0+20)` on the first public `coalition_target` (`176/240` already had `>= 2` frozen in-reach deliberate attackers; `64/240` had `< 2`, including `5` with `< 2` rivals in reach at `T0`, `2` ending before `T0 + 20`, `28` already at War with `>= 2` rivals, and `36` with `< 2` at War).

Games in `primary = NO` where at least `2 - current_attackers` non-attacking frozen in-reach rivals hit each exact same-turn condition (excluding `urgent_front` and `busy_leader_front`):

| Candidate lever | Games (`enough / 240`) | Share of 240 | Why it stopped |
|---|---:|---:|---|
| `no_force` alone (`best=Contain`, `!urgent_front`, `!busy_leader_front`, `never_war`) | `14 / 240` | 5.8% | Drops once visible fighting is required |
| `no_force` alone + `can_strike` + any visible rival fighting (`>= 40` str) | `6 / 240` | 2.5% | Allows same city; below 4 pp bar |
| `no_force` alone + `can_strike` + `coalition_fronts > 0` (distinct theatre) | `3 / 240` | 1.2% | Fog of war hides far fronts; `busy_leader_front` already handles public captures |
| `no_force` alone + `can_strike` + distinct-theatre visible strength `>= 40` | `1 / 240` | 0.4% | Still `1/240` even including late joiners |
| `peace_credibility` alone (already passes `no_force`, flips `Contain` to best) | `10 / 240` | 4.2% | Deliberate AI rule: keeping one's word after a Peace |
| At War `>= 4t`, combat units present, `!home_threatened`, `!other_wars`, `0` attacks (`able_but_idle`) | `12 / 240` | 5.0% | `70 / 974` rivals across all 240 games; traced below |
| At War `>= 4t`, `home_threatened >= half` war turns (`defending_home`) | `11 / 240` | 4.6% | Home defense |
| At War `< 4t` in window (`late_or_brief_war`) | `13 / 240` | 5.4% | Joined late or window closed |
| Core/rule constraints: Peace truce (`21`), Allied to leader (`12`), Units inside borders (`10`) | `21 / 12 / 10` | 8.8% / 5.0% / 4.2% | Out of AI-only scope / shouldn't betray |

## 70-rival `able_but_idle` trace and power check

Tracing all `70` `able_but_idle` rivals across their `58` seeds (`sim-example.yml` run `52929460196`, `733` war-turns, `7,356` combat unit-turns) showed:

- **Right to wait or unable to attack (`56 / 70`, 80.0%):** unreachable water/mountain/closed-border barrier (`19`), garrison minimum only (`avg_combat_units <= own_cities + 0.5`, `12`), melee-only army with `0` shooters facing only walled cities and no favorable unit strike (`8`), far away `min_dist > 8` (`6`), outgunned everywhere (`6`), no target city seen (`5`).
- **Safe pillage within 3 hexes only (`2 / 70`, 2.9%).**
- **Genuine surplus army and sensible combat attack available (`12 / 70`, 17.1%; `11 / 240 = 4.6%` of games):** `7` were already marching closer (`>= 15` unit-moves via `campaign` / `execute_operation`), and only **`4 / 240` (1.7%)** occurred in games where the runaway won.

With `~50%` of runaways already stopped (`114/240` on `4590001..=4590240`, `138/240` on `4592001..=4592240`), flipping even 100% of those `4 / 240` games yields `<= 1.7 pp`. Detecting a `+1.5` to `+2.0 pp` shift at 80% power (`two-sided alpha = 0.05`) requires **2,941–8,719 paired games** (15–25% discordant rate) or **9,804–17,435 games per arm** unpaired; even `+5.0 pp` needs 469–783 paired games.

## What evidence would reopen it

- A **core rule or diplomatic-mechanic change** approved by the maintainer (for example, changing Peace-truce or coalition-pact rules, or exposing shared coalition intelligence across fog of war) that opens a single lever with at least `+5 pp` of verified headroom on stopping runaways.
- A **tactical coordination bottleneck** measured inside the `73%` of games that already have `>= 2` attackers (where the runaway still wins `~50%` of the time) — for example, showing that premature Peace-outs, uncoordinated attack timing, or failing to focus a single weak front accounts for `>= 10%` of runaway wins on fresh games.
