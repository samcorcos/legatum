# A doomed garrison leaving a 0 HP city costs nothing (#482, lead 2)

2026-12-02, rules 85, master `3b0498d0`.

**Question.** The nonlethal-sortie diagnostic (`02-nonlethal-defensive-sortie.md`) saw Hard order a 20 HP garrison out of a 0 HP capital to recover. Does staying keep the city?

**Method.** A temporary, uncommitted arena on the lead-1 pattern (`crates/ai/tests/wounded_withdrawal.rs`): a Byzantine city at 0 HP with one wounded garrison and Mongol attackers beside it, 10 layouts × 32 paired dice seeds, five turns of full `resolve_turn` against default Hard, every order set validated. Arms: shipped Hard, the garrison held on turn 1 only, and the garrison held every turn.

**Result.** No discordant pair in any layout.
- Wherever Hard sends the garrison out (`garrison_doomed` true: 20 or 35 HP Spearman or a 20 HP Horseman against one or two Keshigs, a Horseman and a Keshig, or a Keshig two hexes out, capital or not), all three arms lose the city in 32 of 32 runs and the garrison never survives. One Keshig charge kills a 20 HP Spearman and takes the city in the same move.
- Where staying can win (a 50 HP Spearman against a 50 HP Keshig), Hard already stays: 5 of 32 lost in every arm. A 45 HP Spearman against a full Horseman also stays, and loses 32 of 32 either way.
- For Byzantium the capital's fall also takes its other cities and units, so a garrison that flees is lost with it.

**Conclusion.** `garrison_doomed` fires only when the garrison's minimum-roll damage already kills it, so leaving changes nothing. No rule or gene change. The defence gap is upstream: a capital reaching 0 HP with a garrison under 50 HP. Leads that remain: kill sorties the adaptive opponent punishes (lead 3) and keeping a capital's HP and garrison above the one-charge line.
