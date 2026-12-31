# Runaway joint-attack diagnostic screening and why Increment 2 stopped without code

**Date:** 2026-12-31  
**Context:** Follow-up to the side-war diversion fix (#4648, tested commit `6beee8f757`, based on `12e6b21530`) under #3937 (Limited Wars standard, 6-player random all-factions Hard FFA).  
**Status:** Stopped without code; #3937 stays open for the maintainer.

## Takeaway

Run same-turn diagnostic screening and a power check before writing an AI follow-up. On `6beee8f757` (`4590001..=4590240`, `N = 240`), **73.3% (176/240)** of first runaway episodes already had two or more frozen in-reach rivals making deliberate unit attacks on the runaway within 20 turns. Across the remaining 26.7% (64/240) and a follow-up trace of 70 at-War non-attackers, no single safe AI-only screen showed enough scope to justify an implementation or a detectable gain on whether the first runaway won. We found insufficient evidence to proceed with an AI-only Increment 2.

## What we tried and why the force-check split was withdrawn

An initial Increment 2 prototype (`0642a74401`) divided `unseen_share` and `prospective` emergency purchases in `reachable_war_force_by` equally across active fronts. Pre-results review identified three design flaws:

1. `reachable_war_force_by` is shared across `Contain`, `Campaign`, alliance/bloc valuation, join bonuses, and second-front operations, altering diplomacy before any public coalition target exists.
2. Dividing local emergency purchases and counting any damaged unit near the sole city let a 1-HP token at the same city trigger a full front split.
3. The earlier diagnostic summarized modal blockers across turns rather than same-turn gating, overstating how many games `no_force` alone gated.

We cancelled its benchmark runs (`52926216385`, `52926220223`, `52926223730`) before reading any results, retired seeds `4593001..=4593480`, deleted the prototype branch, and ran read-only same-turn diagnostic screening on `6beee8f757` before designing a replacement.

## Diagnostic screening on `6beee8f757` (`4590001..=4590240`, `N = 240`)

Read-only `sim-example.yml` run `52927662080` recorded first-episode outcomes over half-open `[T0, T0+20)` on the first public `coalition_target`:
- `176 / 240` (`73.3%`) had `>= 2` frozen in-reach deliberate attackers (`primary = YES`; first target won `89 / 176 = 50.6%`).
- `64 / 240` (`26.7%`) had `< 2` attackers (`primary = NO`; first target won `37 / 64 = 57.8%`; `5` had `< 2` rivals in reach at `T0`, `2` ended before `T0 + 20`). Only `9 / 64` had `>= 2` in-reach rivals already at War at `T0` (`55 / 64` had fewer); `28 / 64` had `>= 2` in-reach rivals **ever** at War during `[T0, T0+20)` (not necessarily simultaneously) and `36 / 64` had `< 2`.

The table below is **diagnostic screening** on the `64` `primary = NO` games. A rival meets a screen if it triggers on at least one sampled turn in `[T0, T0+20)` (different rivals in a game may trigger on different turns), and a game counts when at least `2 - current_attackers` non-attacking frozen in-reach rivals meet that screen. Screens **overlap**: across the 11 numeric screens below, `32 / 64` games match multiple screens and `13 / 64` match none. Raw best candidate before live planner filtering, search, and plan stickiness does not prove a blocked declaration, and visible military strength of other at-War rivals near the target is a proxy for fighting.

| Diagnostic screen (`never_war` = no War in `[T0, T0+20)`) | Games (`enough / 240`) | Share of 240 | Notes |
|---|---:|---:|---|
| `no_force` alone (`never_war`, `best=Contain`, `!urgent_front`, `!busy_leader_front`) | `14 / 240` | 5.8% | Drops once visible fighting proxy is required |
| `no_force` alone + `can_strike` + any visible at-War rival strength `>= 40` near target | `6 / 240` | 2.5% | Allows same city |
| `no_force` alone + `can_strike` + `coalition_fronts > 0` (distinct theatre) | `3 / 240` | 1.2% | Fog of war hides far fronts; `busy_leader_front` already covers public captures |
| `no_force` alone + `can_strike` + distinct-theatre visible strength `>= 40` | `1 / 240` | 0.4% | Still `1/240` when late joiners are included |
| `peace_credibility` alone (`never_war`, already passes `no_force`, flips `Contain` to raw best) | `10 / 240` | 4.2% | Deliberate AI rule: keeping one's word after Peace |
| At War `>= 4t`, combat units present on `> half` of war turns, `< half` home-threatened, `< half` other wars (`able_but_idle`) | `12 / 240` | 5.0% | `70` rivals across all 240 games; traced below |
| At War `>= 4t`, home-threatened `>= half` war turns | `11 / 240` | 4.6% | |
| At War `< 4t` in window | `13 / 240` | 5.4% | |
| Rule/diplomatic screens (`never_war`): Peace truce (`21`), Allied to leader (`12`), Units inside borders (`10`) | `21 / 12 / 10` | 8.8% / 5.0% / 4.2% | Truce is `35/240` if not restricted to `never_war` |

## Trace of 70 selected at-War non-attackers and power check

Across all `240` games (`974` frozen in-reach rivals), `197` were ever at War in `[T0, T0+20)` with `0` deliberate attacks. Run `52929460196` traced the `70` selected rivals (`58` seeds, `733` war turns, `7,356` combat unit-turns) that had `>= 4` sampled war turns and **each separately** had home threat (`25/70` had some), another war (`12/70` had some), and zero combat units (`2/70` had some) on fewer than half of their sampled war turns (`43/70` had none of the three on any sampled turn).

Reproducible heuristic opportunity screens across the `70` rivals:
- **`40 / 70` (57.1%)** triggered **none** of the four heuristic opportunity flags (`weak_city_available`, `sensible_unit_strike_available`, `sensible_ranged_poke_available`, `safe_pillage_within_3`).
- **`4 / 70` (5.7%)** triggered **safe-pillage flag only** (`2` on `>= 2` turns with `0` pillage orders).
- **`26 / 70` (37.1%)** triggered the **`weak_city_available`** force/proximity flag (`5` also triggered `sensible_unit_strike_available`; `0` triggered `sensible_ranged_poke_available`).

Narrowing the `26` by a heuristic spare-army screen — `weak_city_available` or `sensible_unit_strike_available` flagged, mean `combat_units - own_cities > 0.5`, excluding rivals with `0` near shooters + any `best_city_walls` + no strike flag (note: `best_city_walls` reflects one selected city and mean army size does not guarantee simultaneous spare units and a legal strike) — leaves **`12` rivals on `11` seeds** (`8/12` also had `>= 15` aggregate `moving_closer_units` orders across sampled turns, not joined per unit or to executed moves). Only **`2`** of those `11` games lacked a second attacker (`4590048`, `4590124`; both had 1 attacker and only `4590124` had a runaway win), and **`4 / 11` (`4 / 240` = 1.7% overall)** had a runaway win.

`4 / 240` is the sample scope for that heuristic screen alone. Defining "stopped" as **the first `coalition_target` did not win the game** (`114 / 240 = 47.5%` on `6beee8f757`, `4590001..=4590240`), normal approximations at 80% power (`two-sided alpha = 0.05`, nominal `50%` base rate) require:
- **+1.5 pp:** `5,231`–`8,719` paired games (`15%`–`25%` assumed discordance), or `17,435/arm` unpaired.
- **+2.0 pp:** `2,941`–`4,904` paired games, or `9,804/arm` unpaired.
- **+5.0 pp:** `469`–`783` paired games, or `1,562/arm` unpaired.

## What evidence would reopen it

- A **core rule or diplomatic-mechanic change** approved by the maintainer (for example, changing Peace-truce or coalition-pact rules, or exposing shared coalition intelligence across fog of war) that opens a single lever with at least `+5 pp` of verified scope on stopping runaways.
- A **tactical coordination bottleneck** measured inside the `73%` of games that already have `>= 2` attackers (where the first target still wins `~50%` of the time) — for example, showing that premature Peace-outs, uncoordinated timing, or failing to focus a single weak front accounts for `>= 10%` of runaway wins on fresh games.
