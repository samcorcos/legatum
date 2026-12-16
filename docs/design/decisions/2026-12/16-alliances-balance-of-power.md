# Alliances against a runaway are the game's balance-of-power mechanism

**Date:** 2026-12-16

**Decision:** The alliance system is Legatum's core balance-of-power mechanism. Its purpose is to keep the game contestable: when one empire visibly pulls ahead, the others ally against it, as human players do at a table.

- **Natural, never arbitrary.** A rule that penalizes the leader for leading ("the leader gets an x% penalty") feels like cheating and is not wanted. Rivals choosing to ally against a runaway is wanted. Pillar 8 (no homogenizing) is not an objection to it.
- **What it solves.** Not whether the leader wins. An empire that gets slightly ahead, keeps the lead all game and wins is fine. The problem is the runaway: the winner is decided by turn 100 and the remaining hours only wait for it. A leader who is technically winning but still feels beatable is fine; one with half the map who is clearly going to win makes the rest of the game a waste of time.
- **Humans are treated like anyone else.** The AI gangs up on a human leader as hard as humans would on each other.
- **Showing strength has a cost.** Because rivals react to visible strength, looking too strong gets an empire attacked, and hiding strength is a real skill.
- **Signals and levers are found by experiment.** The alliance and threat system is tested and climbed the way the Hard AI genes are, with many experiments, not hand-picked constants. This reopens the 2026-12-10 rejection of automatic search over AI genes (#1223) for this subsystem only, and it starts with the headroom check that rejection asks for.
- **Starting hypothesis, to be tested, not assumed.** How the maintainer reads the ledger, in order: most Science (the timer that decides who wins), most cities (drives Science and the long-term economy), biggest army and whether it is near, then VP. VP says little for most of the game: empires sit at 4 to 5 VP for the first two thirds, then rush to 10 before anyone can stop them.

- **Wars on several fronts must hurt.** The intended scale (maintainer, 2026-12-16): a one-on-one war is challenging unless the opponent is particularly weak; a two-front war is a bad idea and probably costs cities; a three-front war is a really bad situation, and at no point in the game is it winnable. Today it does not feel that way: "I regularly fight multi-front wars against the AI and I don't really even think about it."
- **Target for the war scale (maintainer, 2026-12-16, "roughly speaking"):** about even on one front, usually losing cities on two, almost never surviving three. Three empires ganging up before the very end of the game should be an "oh shit, I've really overplayed my hand and I might lose now, or at the very least get knocked out of the lead by a big margin" situation.
- **Two or three empires are enough.** Balance of power should not need the whole map ganging up on one empire.
- **A runaway is no fun for the leader either.** "When I'm in the seat of 'I'm winning the game by a lot', it's also not that fun to just press return and wait for the game to end."
- **Diplomacy is multilateral.** Two behaviours the maintainer expects and has not seen from the AI:
  - *Enemy of my enemy.* A player under attack declares War on his attacker's enemy to win the attacker's favour. A seven-year-old tried this unprompted in a live game.
  - *Settle to face the leader.* When X is running away and Y and Z are at war with each other, Y and Z come to terms and turn on X. He has seen AIs fight a long, pointless war elsewhere while nominally at War with him, the runaway leader, and send no troops.
  - Code check on `origin/master` (2026-12-16, `crates/ai/src/diplomacy.rs`): pieces exist but not the behaviour. An Alliance scores +25 for a shared enemy, but nothing makes an attacker more willing to make Peace with an empire that fights its enemy. Peace between two empires is priced higher because of a rival leader only for a war nobody is fighting (gene `dead_war_peace`, `rival_leader_pull`); an active war between Y and Z gets no such pull. `coalition_disengage` covers the opposite case, leaving a coalition war once its target falls behind.

**Why:** The Fable design review of #2042 rejected AI coalition tuning as "a uniform anti-leader rubber band" that homogenizes factions against pillar 8. The maintainer corrected it: "people allying against the leader is actually what would happen in normal gameplay in multiplayer with humans. In a game like Risk, if I see that someone is getting too many units or has too much territory, it's common that I'll say to another player, 'hey, we need to gang up on X or he's going to run away with the game.'" And on the goal: "If they're technically winning, but beating them still feels achievable, that's totally fine. But if someone has half the map and is clearly going to win, then playing the rest of the game is a waste of time."

**This iteration's goal (maintainer, 2026-12-16):** establish how to measure whether the diplomacy system (his short name for the diplomacy, alliance and balance-of-power system together) is working. It must be a metric or set of metrics that can be measured and simulated, so a goal can be set and climbed toward. Changing AI behaviour comes after the measure exists.

**Not decided yet:** the metric the system is tuned against. The maintainer agreed the shape (2026-12-16): the number to climb on is dead time, the turns played after the outcome is settled, with "was the leader still beatable by two or three rivals combined when they acted" as the test of whether alliances acted in time. What counts as settled is not defined yet; it is to be found from recorded games and simulations, not assumed. Faction win-rate spread is not the measure; faction balance stays with drawbacks and identity (pillar 8).

**Supersedes:** the pillar 8 objection in the 2026-12-16 design review on #2042. The review's evidence stands: more wars and Alliances against the leader did not change who won (`docs/learnings/2026-12/02-vp-hold-contain-coalition-paired.md`, `docs/sim-results/2026-12-05-coalition-pact.md`).

**Issue/PR:** #2042
