# Diplomacy: how we build it today

This living document holds our current working concepts, coupled-systems map, exploit tests, and open hypotheses for implementing [`principles-of-diplomacy.md`](principles-of-diplomacy.md). Unlike the principles, **nothing here is a hard rule** — any concept may be revised or replaced when real games or experiments show a better way.

Live rules live in [`.claude/skills/legatum-rules/references/diplomacy.md`](../../.claude/skills/legatum-rules/references/diplomacy.md), settled decisions in [`docs/design/decisions/`](decisions/README.md), measured results in `docs/learnings/`, and the continuous campaign loop in [`docs/ops/loops/diplomacy.md`](../ops/loops/diplomacy.md) ([#3937](https://github.com/samcorcos/legatum/issues/3937)).

## Working concepts

### 1. Standing deterrence and pincer blocs
- **Principles served:** 1 (Balance), 4 (Show up), 7 (Geography & resources).
- **Current approach:** Pre-war Alliance pricing rewards peaceful pincer partners across a mutual threat, and routed war plans price automatic defensive allies scaled by reach without adding deterrence for runaway leaders or victory holders.
- **Evidence:** `ally_deterrence` raised same-state Alliance deterrence from 5.7% to 26.4% ([`29-ally-deterrence-1a.md`](../learnings/2026-12/29-ally-deterrence-1a.md)); `defensive_bloc` scored 625–575 across 1,200 paired games (`p = 0.0504`, [`29-defensive-bloc-2a.md`](../learnings/2026-12/29-defensive-bloc-2a.md)).
- **What would change our mind:** Megabloc stalemates, increased dead turns, or human exploits using distant/unarmed paper allies as free shields.

### 2. Composite war effort and lightweight second fronts
- **Principles served:** 4 (Show up), 7 (Geography & resources).
- **Current approach:** Measure wartime contribution by observable harm that forces an enemy to rethink strategy — enemy units injured or killed, city and siege damage, improvements pillaged, and visible enemy forces engaged or pinned on another front. Compute every breakdown strictly from evidence legally visible to that viewer (verified by a two-identical-views no-leak test: identical `PlayerView`s with different unseen enemy movements must produce identical outputs). Explore lightweight raiding/pinning second fronts rather than requiring a full city-taking `Strike`.
- **Evidence:** In six-player Hard sims, each enemy army reaching a defender's cities is associated with ~14 percentage points of additional 30-turn city loss while paper declarations add almost nothing ([`17-armies-at-the-front-decide-the-war-scale.md`](../learnings/2026-12/17-armies-at-the-front-decide-the-war-scale.md)). Rigid full-`Strike` second-front aid (#4025) found 0 eligible starts across 1,053 ally-attacked turns; human multiplayer play (Athens–Switzerland) showed even two northern units pulling half an attacker's army and exposing a weak flank.
- **What would change our mind:** Replay evidence showing light diversions suicide units without pulling enemy forces, or an observable effort metric that human players can trivially farm with idle border units.

### 3. Public deed history and strategic reputation
- **Principles served:** 2 (Audience), 4 (Show up), 5 (Good name), 6 (Rival you need today).
- **Current approach (planned New-Rule RFC):** Track a transparent public record of diplomatic deeds (betrayals, early separate Peace with effort context, answered calls as reliability deeds rather than war effort) rather than a single hidden or aggregated trust/opinion score. Keep public deed history all game with smooth AI weight decay instead of a sharp 20-turn cliff. Leave private calls and private deals out of public deeds and third-party refusal reasons. Let AIs weight reputation from their exposure, plans, and game phase rather than hard-coded faction loyalty, and never let reputation flip or deter an attack on a runaway leader or victory holder.
- **Evidence:** Hidden trust was cut on 2026-10-03 because players could not see it ([`2026-10.md`](decisions/2026-10.md)); live 20-turn betrayal records already exist ([`diplomacy.md`](../../.claude/skills/legatum-rules/references/diplomacy.md)), while early separate Peace currently carries no recorded history.
- **What would change our mind:** Playtests showing deed lists are noisy or unreadable compared to a simpler visible signal, or evidence that all-game memory locks out mid-game realignment.

### 4. Early separate Peace vs. honourable exit
- **Principles served:** 3 (Limited wars), 4 (Show up), 5 (Good name).
- **Current approach (planned New-Rule RFC):** Leaving a shared war early via separate Peace (which still requires the opponent's consent) records a distinct early-exit deed whose reputation weight fades as the war drags on and as the empire contributes observable war effort, disappearing when collapsing or under war-weariness forced Peace ([`29-limited-wars.md`](decisions/2026-12/29-limited-wars.md)). An alliance, coalition, or reputation rule never prevents a team from offering or accepting an otherwise legal separate Peace.
- **Evidence:** Isolated AI-only peace suppression (#4045) found all 28 candidate turns rightfully exempt; without a visible shared-war expectation, allies either abandon immediately or stay trapped.
- **What would change our mind:** Evidence that separate-peace penalties create frustrating war locks or stall limited wars past target turn counts.

### 5. Limited wars and conquest backlash
- **Principles served:** 2 (Audience), 3 (Limited wars).
- **Current approach:** The rule in every game ([`29-limited-wars.md`](decisions/2026-12/29-limited-wars.md), [`29-limited-wars-standard.md`](decisions/2026-12/29-limited-wars-standard.md)): occupied cities remain legally owned until Peace names what changes hands, war-weariness exhaustion starts a two-turn countdown to forced Peace, and annexing 3 conquest points qualifies a team for coalition targeting (victory holders and near-winners still take priority; otherwise the qualifying team with the most conquest points is targeted). *(Note: the visible 3-point threshold is an intentional beta experiment monitored for players parking at 2 points.)*
- **Evidence:** Shipped as an opt-in beta in #4048 (#4041); the 2026-12-16 uploaded-games baseline ([`16-alliances-balance-of-power.md`](decisions/2026-12/16-alliances-balance-of-power.md)) found only 9% and 8% of human empires facing two or three+ enemy teams lost a city net over 30 turns (vs. 35% and 53% for AI defenders), with 82% human favourite conversion vs. 16% for AIs.
- **What would change our mind:** Fewer than half of 3-conquest treaties drawing a second front within 5 turns, wars still exceeding 30 turns, or players systematically parking at 2 conquest points to dodge coalitions.

### 6. Market-rate deals and natural-language coordination
- **Principles served:** 4 (Show up), 7 (Geography & resources), Table Test.
- **Current approach:** Deals clear with readable breakdowns and zero private-income leaks (Pillar 5). Price upfront and per-turn commitments against live exit rules (120-Gold betrayal fee inside the 10-turn Alliance window, free peaceful exit after 10 turns without cancelling 30-turn GPT). For nuanced allied coordination ([#4078](https://github.com/samcorcos/legatum/issues/4078)), explore a natural-language chat negotiation interface backed by a fast small typed-decision/classification model that parses player requests into confirmed deterministic orders priced by the ordinary AI, with a clean deal-table fallback for offline and headless play.
- **Evidence:** Upfront Gold Alliance upkeep rescue merged (#4049); isolated AI-to-AI paid Alliance retries (#4046 part 2) had 0/85 incremental acceptances vs. 6/85 overpayments.
- **What would change our mind:** Latency, offline friction, or player tests showing structured deal-table actions beat chat parsing for clarity and speed.

### 7. Coalition transit and border passage
- **Principles served:** 1 (Balance), 7 (Geography & resources).
- **Current approach:** You can't declare War while your units are in the other empire's territory (#4136, `decisions/2026-12/29-no-war-from-inside.md`), so an army let through can't attack from beside your cities. Nothing is expelled when borders close or War starts. The AI guards against such an attack still stand from before the rule: they blocked 329/337 coalition transit requests in #4061. The next step for coalition transit is to relax those guards and measure it.
- **Evidence:** In #4061, in all 19 observed non-declarations where a seat knew a city and was free to declare during a victory hold, a neutral empire lay between that seat and the holder; in the two paired follow-ups, granting passage added no attacks on the target.
- **What would change our mind:** Evidence that AI empires still can't grant passage safely with the guards relaxed, for example because an army walks out and declares War from just outside the border.

## Coupled-systems map

Evaluate mechanisms in their loop before shipping or discarding an isolated half (isolated experiments `#4025`, `#4045`, `#4046` part 2, `#4051`, `#4060`, `#4061` all hit causal stop bars):

| Loop | Halves that depend on each other | Failure with only one half | Current human exploit to test |
| --- | --- | --- | --- |
| **Deterrence** | Attackers price allies ↔ allies actually fight | Paper bluffs, or aid nobody feared | Signing a distant or unarmed ally as a free shield |
| **Second front** | Light diversion / raiding ↔ defending ally uses the relief | Raiders die for nothing, or defender stays pinned | Parking two idle units near a border and claiming effort credit |
| **Separate Peace** | Early-exit reputation cost ↔ time & observable effort credit | War-lock trap, or costless desertion | Sitting out the clock with zero war effort |
| **Reputation** | Public deed history ↔ partners conditioning deals on it | Cosmetic decoration, or opaque refusals | Betraying late, waiting out a cliff, or padding history with cheap treaties |
| **Paid alliances** | Fair upfront/runway pricing ↔ real delivery | Nobody buys, or buyers are robbed | Extracting upfront concessions > 120 Gold early-exit fee, or exiting free at turn 10 while 30-turn GPT continues |
| **Anti-runaway** | Settling side wars ↔ armies marching on the leader | Paper wars, or leader picking rivals off one by one | Leader signing an Alliance (blocks coalition pledge) or truce (blocks a pledged member from launching) with likely coalition members |
| **Limited conquest** | Peace returns occupied land ↔ neighbours punish annexation greed | Endless wars, or unchecked snowballing | Stopping at 2 conquest points and waiting out the 20-turn window |
| **Allied requests** | Player asks plainly ↔ AI prices honestly & follows through | Empty promises, or help players cannot direct | Spamming requests for free AI favours |

## Current gaps to close first

1. **Paper coalition wars:** Clear late leaders face wars on most turns yet rarely lose cities because allies declare without opening effective second fronts or crossing neutral blockers ([`16-alliances-balance-of-power.md`](decisions/2026-12/16-alliances-balance-of-power.md), [`17-armies-at-the-front-decide-the-war-scale.md`](../learnings/2026-12/17-armies-at-the-front-decide-the-war-scale.md)).
2. **Allied wartime coordination:** Both AI-to-AI (lightweight second-front diversion, besieged-ally Gold lend-lease) and human-to-AI (#4078).
3. **Public deed history & composite war effort:** Requires New-Rule RFCs with maintainer approval before merge.
