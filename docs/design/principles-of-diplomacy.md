# Principles of Diplomacy

This charter defines Legatum's diplomacy philosophy, coupled-system rules, and red lines ([#4079](https://github.com/samcorcos/legatum/issues/4079)). It complements the eleven pillars in [`CLAUDE.md`](../../CLAUDE.md), the decisions log in [`docs/design/decisions/`](decisions/README.md), and the code-verified rules in [`.claude/skills/legatum-rules/references/diplomacy.md`](../../.claude/skills/legatum-rules/references/diplomacy.md). Operational campaign workflow, benchmarks, and finish criteria live in `docs/ops/loops/diplomacy.md` (tracked on [#3937](https://github.com/samcorcos/legatum/issues/3937)).

## The ten principles

1. **An Alliance is a bet on shared interests; the rules enforce only defence.**
   - Defenders join an attacked ally automatically; offensive calls to arms, wartime aid, and leaving a war remain choices with strategic consequences ([`2026-10.md`](decisions/2026-10.md)).
   - Breaking an Alliance is always possible and always visible.
   - *Unlike Civ 6:* allies can turn on each other. *Unlike EU4:* a coalition or alliance member may sign its own Peace.

2. **Deterrence works only if defenders turn up.**
   - Attackers must price the allies who will actually join, and those allies must field forces that can hurt the attacker.
   - Each enemy army that arrives at a defender's cities adds roughly 14 points of 30-turn city loss; paper declarations add almost nothing ([`17-armies-at-the-front-decide-the-war-scale.md`](../learnings/2026-12/17-armies-at-the-front-decide-the-war-scale.md)).
   - Distant or unarmed allies deter nobody.

3. **Help is measured by what it costs the enemy.**
   - Judge wartime contribution by **composite war effort** — anything that genuinely harms the shared enemy and forces them to rethink strategy: enemy units injured or killed, city and siege damage, improvements pillaged, and enemy forces diverted or pinned on another front.
   - A small, cheap second front that pulls half an attacker's army off an ally's walls is real help; a bare war declaration is worth nothing.
   - *Unlike EU4:* enemy diversion and front pressure count alongside battles, sieges, and pillaging.

4. **Every war has an honourable exit, but not on day one.**
   - Leaving a shared war early via separate Peace costs reputation. That cost fades as the war drags on and as the empire contributes meaningful composite war effort, and disappears when the empire is collapsing.
   - Nobody is ever hard-locked into a war.
   - A Peace forced by war weariness ([`29-limited-wars.md`](decisions/2026-12/29-limited-wars.md)) is never desertion.

5. **Deeds are public, judgements are private, and refusals give reasons.**
   - Every empire can read what another empire did, to whom, and when (a transparent public record of deeds).
   - What each AI makes of that record remains its own decision, and any refusal names the deed or reason behind it (Pillar 5).
   - There is no single hidden or aggregated trust/opinion score; opaque trust was cut because players could not see it ([`2026-10.md`](decisions/2026-10.md)).
   - *Unlike Civ 6 grievances and EU4 trust:* Legatum shows a history of deeds, not a single balance.

6. **A good name is worth what it will buy you.**
   - An empire values reputation according to its exposure, its military plans, the game phase, and how soon it expects to need partners.
   - An expansionist Sparta may care less about its reputation than a vulnerable Athens because of its board position and strategy — never because of a hard-coded faction loyalty constant.
   - The same Sparta, once cornered or overextended, should start valuing reliable partners.

7. **Every favour has a price, and payment never outlasts the promise.**
   - Protection, passage, strategic supply, and Peace clear at prices both sides can read with zero private-information leaks (Pillar 5).
   - Gold-per-turn deals run 30 turns while an Alliance can be exited after 10; never pay more than the guaranteed commitment window or leave a deal profitably farmable via early exit.

8. **Visible power draws opposition, and nothing shields a leader.**
   - Two or three rivals settle their side quarrels and turn on a runaway ([`16-alliances-balance-of-power.md`](decisions/2026-12/16-alliances-balance-of-power.md)).
   - Balance of power emerges from rivals' self-interest, never an arbitrary penalty for leading (Pillar 11).
   - No treaty, reputation rule, or deterrence term may make a victory holder or runaway leader safer.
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
| **Paid alliances** | Fair upfront/runway pricing ↔ real delivery | Nobody buys, or buyers get robbed | Collecting 30-turn GPT and exiting at turn 10 |
| **Anti-runaway** | Settling side wars ↔ armies marching on the leader | Paper wars, or the leader picking rivals off one by one | Leader signing truces or alliances with likely coalition members to block pact joins |
| **Limited conquest** | Peace returns occupied land ↔ neighbours punish annexation greed | Endless wars, or unchecked snowballing | Stopping at 2 conquest points and waiting out the 20-turn window |
| **Allied requests** | Player asks in plain language ↔ AI prices honestly & follows through | Empty promises, or help players cannot direct | Spamming requests for free AI favours |

**Current evidence anchor:**
- Standing pre-war deterrence and bloc geometry delivered measurable real-game effects (`ally_deterrence` raised same-state Alliance deterrence from 5.7% to 26.4%, [`29-ally-deterrence-1a.md`](../learnings/2026-12/29-ally-deterrence-1a.md); `defensive_bloc` scored 625–575 across 1,200 paired games, `p = 0.0504`, [`29-defensive-bloc-2a.md`](../learnings/2026-12/29-defensive-bloc-2a.md)).
- Isolated mid-war reactive patches (`#4025`, `#4045`, `#4046` part 2, `#4051`, `#4060`, `#4061`) all hit causal stop bars — showing that opportunity frequency, trigger weight (e.g. lightweight diversion vs full `Strike`), and core-rule walls (e.g. unexpelled troops under Open Borders) must be checked before building.

## Red lines

A diplomacy proposal must never:

1. Store or display a single aggregated trust, opinion, or warmonger score.
2. Penalize an empire for leading, or make a runaway leader or victory holder safer.
3. Hard-code loyalty, honesty, or betrayal tendencies by faction identity.
4. Force an empire into an ally's offensive war, or legally forbid separate Peace.
5. Credit bare declarations, signatures, or passive turns as war participation.
6. Leak fogged troop positions, private Gold income, or private deals through a reputation line or refusal breakdown.
7. Gate AI reactions behind a sharp visible cliff that a player can sit just beneath.
8. Let a language model decide, price, or execute treaties directly outside deterministic engine orders.
9. Rescue weak empires artificially for their own sake.
10. Ship an inert half-mechanism on faith, or reject a half-mechanism purely on isolated win rate without checking the coupled loop.

## Historical log reconciliation & open ratifications

Three earlier entries in the decisions log conflict with the 2026-12-29 direction on [#3937](https://github.com/samcorcos/legatum/issues/3937). New-rule RFCs implementing reputation, composite war effort, or allied requests must ratify these explicitly with the maintainer before merging:

| Item | Historical record | Recommended resolution |
| --- | --- | --- |
| **Separate Peace** | [`2026-11.md`](decisions/2026-11.md) states separate Peace is not a betrayal | Amend: record early separate Peace (`left war after N turns` with effort context) as distinct from Alliance betrayal; keep peeling off an ally legal, with cost fading over time/effort or collapse |
| **Betrayal records** | [`2026-11.md`](decisions/2026-11.md) (2026-11-11) cut betrayal records, though betrayal records remain live in [`diplomacy.md`](../../.claude/skills/legatum-rules/references/diplomacy.md) | Formally supersede the 2026-11-11 removal and keep a public deed history |
| **Declined calls to arms** | [`2026-10.md`](decisions/2026-10.md) (2026-10-23) gives declined offensive calls no betrayal or penalty | Keep declining penalty-free while calls stay private; credit answering a call positively (only revisit if calls become public) |
| **Deed memory horizon** | Current betrayals expire sharply at 20 turns | Keep the public deed history all game and let AI weighting decay smoothly instead of dropping off a cliff |
| **War-effort visibility** | Diversion can reveal fogged enemy armies | Allies fighting the same war (who already share vision) see the full composite war-effort breakdown; third parties see only public facts |
| **Turning on a runaway ally** | Unspecified | Record the deed publicly, but have AIs discount it heavily when the target is a runaway leader so reputation never shields a leader |
| **Limited-wars conquest cliff** | [`29-limited-wars.md`](decisions/2026-12/29-limited-wars.md) uses a visible 3-point threshold | Accept for the off-by-default beta and monitor whether players park at 2 points |
| **Offline / headless fallback for requests (#4078)** | New direction | Expose the same minimal typed commitments cleanly when no chat model is running (offline, iPhone, headless sims) |
