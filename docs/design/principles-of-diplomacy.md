# Principles of Diplomacy

This charter defines Legatum's diplomacy philosophy, coupled-system rules, and red lines ([#4079](https://github.com/samcorcos/legatum/issues/4079)). It complements the eleven pillars in [`CLAUDE.md`](../../CLAUDE.md), the decisions log in [`docs/design/decisions/`](decisions/README.md), and the code-verified rules in [`.claude/skills/legatum-rules/references/diplomacy.md`](../../.claude/skills/legatum-rules/references/diplomacy.md). Operational campaign workflow, benchmarks, and finish criteria live in [`docs/ops/loops/diplomacy.md`](../ops/loops/diplomacy.md) (tracked on [#3937](https://github.com/samcorcos/legatum/issues/3937)).

## The ten principles

1. **An Alliance is a bet on shared interests; the rules enforce only defence.**
   - Defenders join an attacked ally automatically; offensive calls to arms, wartime aid, and leaving a war remain choices with strategic consequences ([`2026-10.md`](decisions/2026-10.md)).
   - Under live rules, leaving an Alliance effective inside its 10-turn protected window costs 120 Gold and records a betrayal (so an insolvent empire or a moneyless faction such as the Inca cannot pay to exit early); exiting peacefully after 10 turns is free and leaves existing 30-turn GPT contracts intact. Declaring War on an ally breaks the Alliance and records a betrayal; separate Peace always requires the enemy's consent.
   - *Unlike Civ 6:* allies can turn on each other. *Unlike EU4 coalitions:* a coalition member may sign its own Peace.

2. **Deterrence works only if defenders turn up.**
   - Attackers must price the allies who will actually join, and those allies must field forces that can hurt the attacker.
   - In six-player Hard simulations, each enemy army that arrives at a defender's cities is associated with roughly 14 percentage points of additional 30-turn city loss; paper declarations add almost nothing ([`17-armies-at-the-front-decide-the-war-scale.md`](../learnings/2026-12/17-armies-at-the-front-decide-the-war-scale.md)).
   - Distant or unarmed allies deter nobody.

3. **Help is measured by observable harm to the enemy.**
   - Judge wartime contribution by **composite war effort** — observable actions that genuinely harm the shared enemy and force them to rethink strategy: enemy units injured or killed, city and siege damage, improvements pillaged, and visible enemy forces engaged or pinned on another front.
   - A small, cheap second front that pulls half an attacker's army off an ally's walls is real help; answering a call to arms may be recorded as a reliability deed, but a bare declaration earns zero war-effort credit.
   - *Unlike EU4:* visible front pressure and enemy diversion count alongside battles, sieges, and pillaging.

4. **Every war has an honourable exit, but not on day one.**
   - Leaving a shared war early via separate Peace (which still requires the opponent's consent) should carry a reputation cost. That cost fades as the war drags on and as the empire contributes meaningful composite war effort, and disappears when the empire is collapsing.
   - An alliance, coalition, or reputation rule can never prevent a team from offering or accepting an otherwise legal separate Peace.
   - A Peace forced by war weariness ([`29-limited-wars.md`](decisions/2026-12/29-limited-wars.md)) is never desertion.

5. **Deeds are public, judgements are private, and refusals give reasons — with zero information leaks.**
   - Every empire can read public deeds (what an empire did publicly, to whom, and when). Private calls to arms, private deals, and fogged unit movements stay strictly out of public deeds and third-party refusal reasons.
   - Every breakdown and war-effort calculation shown to a viewer may use **only evidence legally visible to that viewer** — even allies who share map vision must never receive diversion credit computed from unseen enemy reserves in fog or hidden planner intent (verified by a two-identical-views test: identical `PlayerView`s with different unseen enemy moves must produce identical breakdowns and scores).
   - What each AI makes of public deeds remains its own judgement, and any refusal names the visible deed or reason behind it (Pillar 5). There is no single hidden or aggregated trust/opinion score; opaque trust was cut because players could not see it ([`2026-10.md`](decisions/2026-10.md)).
   - *Unlike Civ 6 grievances and EU4 trust:* Legatum shows a history of deeds, not a single balance.

6. **A good name is worth what it will buy you.**
   - An empire values reputation according to its exposure, its military plans, the game phase, and how soon it expects to need partners.
   - An expansionist Sparta may care less about its reputation than a vulnerable Athens because of its board position and strategy — never because of a hard-coded faction loyalty constant.
   - The same Sparta, once cornered or overextended, should start valuing reliable partners.

7. **Every favour has a price, and payment never outlasts the promise.**
   - Protection, passage, strategic supply, and Peace clear at prices both sides can read with zero private-information leaks (Pillar 5).
   - Because GPT deals run 30 turns, peaceful Alliance exit is free after 10 turns without cancelling GPT, and early exit inside 10 turns costs 120 Gold, deals must be priced and guarded against both profitable early paid exits (when upfront concessions exceed the 120 Gold fee) and turn-10 free exits.

8. **Visible power draws opposition, and nothing extra shields a leader.**
   - Two or three rivals settle their side quarrels and turn on a runaway ([`16-alliances-balance-of-power.md`](decisions/2026-12/16-alliances-balance-of-power.md)).
   - Balance of power emerges from rivals' self-interest, never an arbitrary penalty for leading (Pillar 11).
   - Existing legal rules (such as active truces or automatic defensive joins) still apply symmetrically, but no AI deterrence bonus, alliance hesitation, or reputation penalty may ever flip or deter an attack against a runaway leader or victory holder.
   - Eliminating weak empires is acceptable; weak civs may seek protection, but the game never rescues them artificially ([`26-elimination-ok-multipolar-endgame.md`](decisions/2026-12/26-elimination-ok-multipolar-endgame.md)).

9. **Humans and AIs sit at the same table.**
   - AIs judge a human's deeds, strength, and offers by the same standards they apply to each other, using only what their own `PlayerView` legally sees (Pillar 6).
   - Target war scale from [`16-alliances-balance-of-power.md`](decisions/2026-12/16-alliances-balance-of-power.md): about even on one front, usually losing cities on two, almost never surviving three.

10. **Ask in words, commit in orders.**
    - Avoid brittle menu sprawl for nuanced allied coordination ([#4078](https://github.com/samcorcos/legatum/issues/4078)).
    - A fast typed-decision or intent-classification model may translate a player's plain-language request into a structured candidate commitment, which the player confirms and the deterministic engine records.
    - The ordinary AI prices the commitment (weighing perceived military cost against strategic and reputation value) and only accepts commitments it can actually execute; an opaque model without a readable breakdown never directly drives in-app Hard decisions (Pillar 5).

## Coupled-systems map

Diplomatic mechanics fail when evaluated or shipped as isolated halves. Before designing or rejecting a change, identify which loop it belongs to, whether its counterpart exists, and how a human could exploit it.

| Loop | Halves that depend on each other | Failure with only one half | Human exploit to guard against |
| --- | --- | --- | --- |
| **Deterrence** | Attackers price allies ↔ allies actually fight | Paper bluffs, or aid nobody feared | Signing a distant or unarmed ally as a free shield |
| **Second front** | Light diversion / raiding ↔ defending ally uses the relief | Raiders die for nothing, or defender stays pinned | Parking two idle units near a border and claiming credit |
| **Separate Peace** | Early-exit reputation cost ↔ time & composite effort credit | Unfair war-lock trap, or costless desertion | Sitting out the clock with zero war effort |
| **Reputation** | Public deed history ↔ partners conditioning deals on it | Cosmetic decoration, or opaque refusals | Betraying late, waiting out a short cliff, or padding history with cheap treaties |
| **Paid alliances** | Fair upfront/runway pricing ↔ real delivery | Nobody buys, or buyers get robbed | Extracting upfront concessions exceeding the 120 Gold early-exit fee, or exiting free at turn 10 while 30-turn GPT continues |
| **Anti-runaway** | Settling side wars ↔ armies marching on the leader | Paper wars, or the leader picking rivals off one by one | Leader signing an Alliance (blocks the coalition pledge itself) or a truce (blocks a pledged member from launching) with likely coalition members |
| **Limited conquest** | Peace returns occupied land ↔ neighbours punish annexation greed | Endless wars, or unchecked snowballing | Stopping at 2 conquest points and waiting out the 20-turn window |
| **Allied requests** | Player asks in plain language ↔ AI prices honestly & follows through | Empty promises, or help players cannot direct | Spamming requests for free AI favours |

**Current evidence anchor:**
- Standing pre-war deterrence and bloc geometry delivered measurable real-game effects (`ally_deterrence` raised same-state Alliance deterrence from 5.7% to 26.4%, [`29-ally-deterrence-1a.md`](../learnings/2026-12/29-ally-deterrence-1a.md); `defensive_bloc` scored 625–575 across 1,200 paired games, `p = 0.0504`, [`29-defensive-bloc-2a.md`](../learnings/2026-12/29-defensive-bloc-2a.md)).
- Isolated experiments (`#4025`, `#4045`, `#4046` part 2, `#4051`, `#4060`, `#4061`) all hit causal stop bars — showing that opportunity frequency, trigger weight (e.g. lightweight diversion vs full `Strike`), and core-rule walls (e.g. unexpelled troops under Open Borders) must be checked before building.

## Red lines

A diplomacy proposal must never:

1. Store or display a single aggregated trust, opinion, or warmonger score.
2. Penalize an empire for leading, or let extra AI deterrence or reputation penalties flip or deter an attack against a runaway leader or victory holder.
3. Hard-code loyalty, honesty, or betrayal tendencies by faction identity.
4. Force an empire into an ally's offensive war, or let an alliance, coalition, or reputation rule prevent a team from offering or accepting an otherwise legal separate Peace.
5. Credit bare declarations, signatures, or passive turns as war participation (answering a call may be a reliability deed, never war effort).
6. Leak fogged troop movements, hidden planner intent, private Gold income, private calls, or private deals through a reputation line, war-effort breakdown, or refusal reason.
7. Gate AI reactions behind a sharp visible cliff that a player can sit just beneath *(explicit beta exception: the off-by-default Limited wars beta's visible 3-point conquest trigger in [`29-limited-wars.md`](decisions/2026-12/29-limited-wars.md), monitored for players parking at 2 points)*.
8. Let a language model decide, price, or execute treaties directly outside deterministic engine orders.
9. Rescue weak empires artificially for their own sake.
10. Ship an inert half-mechanism on faith, or reject a half-mechanism purely on isolated win rate without checking the coupled loop.

## Charter ratification vs future New-Rule approval

Ratifying this charter adopts the ten principles, coupled-systems map, and red lines as design guidance for `#3937` and future diplomacy work. It does **not** pre-approve any core rules change: every New-Rule change (public deed history, composite war effort, early separate-peace recording, Open Borders expulsion, or chat-driven requests) still requires its own RFC, branch evidence, independent review, and explicit maintainer approval before merging.

### Historical log reconciliation

| Item | Historical log / live status | Relationship to this charter |
| --- | --- | --- |
| **Declined calls to arms** | [`2026-10.md`](decisions/2026-10.md) (2026-10-23) gives declined offensive calls no betrayal or penalty; calls remain private between allies | **Agrees:** keep declines penalty-free while calls stay private; answering a call may be credited as a reliability deed (not war effort) |
| **Separate Peace** | [`2026-11.md`](decisions/2026-11.md) (2026-11-06) states separate Peace is not a betrayal | **Coexists or amends:** recording early separate Peace (`left war after N turns` with observable effort context) as a distinct deed keeps peeling off an enemy's ally legal and non-betrayal, while allowing AI partners to price early desertion |
| **2026-11-11 Simplification round 2** | [`2026-11.md`](decisions/2026-11.md) (2026-11-11) proposed folding calls into plain war, free Alliance exits, and removing betrayal records — none of which matches live rules (`WarCall`, 120-Gold early exit fee, and 20-turn betrayal records all ship in [`diplomacy.md`](../../.claude/skills/legatum-rules/references/diplomacy.md)) | **Reconcile explicitly:** formally supersede the unshipped 2026-11-11 betrayal-record removal when the Reputation RFC lands |

### Open design defaults to confirm on upcoming New-Rule RFCs

| Question | Recommended default |
| --- | --- |
| **Deed memory horizon** | Keep public deed history all game and let AI weighting decay smoothly instead of dropping off a 20-turn cliff |
| **War-effort visibility** | Compute every war-effort breakdown strictly from evidence legally visible to the viewer (passing the two-identical-views no-leak test); third parties see only public deeds |
| **Turning on a runaway ally** | Record the public deed as normal, but forbid reputation from flipping or deterring an attack on a runaway leader or victory holder |
| **Limited-wars conquest threshold** | Keep the visible 3-point threshold as an explicit exception for the off-by-default beta and monitor whether players park at 2 points |
| **Offline / headless fallback for requests (#4078)** | Expose the same minimal typed commitments cleanly on the deal table when no chat model is running (offline, iPhone, headless sims) |
