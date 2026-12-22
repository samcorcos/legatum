# 2026-12-20 · Air balance: Fighters guard as far as they strike; a level-3 Bomber no longer one-shots same-era infantry

**Maintainer guidance (2026-12-20, chat).** A playtester who had played five factions said the late game converges on one plan, "save up until Bombers, then take over the world". The maintainer's reading:

- The frustration is units being erased because the opponent has Bombers, with no practical defence. Fix that with effective Fighter counterplay, including whether AI empires build, base and guard Fighters in time, not with a rigid ban on every one-shot.
- Fighters stay the counter to Bombers (no flak or earlier ground anti-air; issue 2058 stays closed).
- Promotions stay 10% of base strength per level for every unit, aircraft included, for simplicity.
- A level-3 Bomber immediately destroying full-health, same-era, level-1 infantry in the open feels wrong. A level-4 one-shot may be reasonable. Two new Bombers killing in one turn is acceptable.
- Lowering Bomber base strength is acceptable if needed. Specializing as a Dive Bomber is fine.
- These are guidance, not approved exact values.

**Decision (rules 164; the exact numbers are the agent's, open to change).**

1. **A Fighter or Biplane on guard intercepts strikes as far from its city as it strikes**: Biplane 3 tiles, Fighter 5, Jet Fighter 6, Stealth Fighter 7 (were 2, 4, 4 and 5). One rule replaces two constants. A Fighter's cover grows from 61 tiles around its city to 91, a Jet Fighter's to 127; a Bomber reaches 8 tiles (217).
2. **Bomber strike strength is set by one stated rule**: the highest at which a level-3 Bomber does not destroy a full-health level-1 melee-line unit of its own era in the open with one strike, while a level-4 one does. That is design 61, 57 and 62 for the Bomber, Jet Bomber and Stealth Bomber (all 64 before).
3. **Strikes on city health are unchanged**: the Bomber's bonus against cities rises by what the strike lost (design 20 to 23, 27 and 22). Bombers remain the answer to Walls.

4. **Normal AI empires run the Fighter guard too** (build the missing Fighters, base them at the front, hold them on guard, upgrade Biplanes first); Easy stays without. It was Hard-only, so below Hard a Bomber push met Fighters that were owned but not on guard where it mattered. This is the same decision made better, not a bonus (pillar 6). Hard's Bomber offence and Oil genes stay Hard-only.

Exact strikes, same era, full health, open ground (combat has no roll):

| | New on new | Two new on new | Level 3 on level 1 | Level 4 on level 1 |
|---|---:|---:|---:|---:|
| Bomber on Infantry, before | 59 | 118 | 117 | 155 |
| Bomber on Infantry, now | 50 | 100 | 92 | 127 |
| Jet Bomber on Mechanised Infantry, before | 67 | 134 | 149 | 213 |
| Jet Bomber on Mechanised Infantry, now | 45 | 90 | 88 | 122 |
| Stealth Bomber on Hunter-Killer, before | 48 | 96 | 112 | 168 |
| Stealth Bomber on Hunter-Killer, now | 43 | 86 | 96 | 143 |

**Why these and not others.**

- A smaller level bonus for aircraft (5% or 6% a level) met the same target without touching new Bombers. Rejected by the maintainer: promotions stay 10% everywhere.
- One strike number for all three Bombers (57) is simpler but weakens the Bomber and the Stealth Bomber more than the target needs. Damage follows the strength gap, and the era curve widens that gap, so each era needs its own number to land on the same outcome.
- With 10% levels, a level-3 Bomber always deals 2.3 to 3.1 times what a new one does. So no Jet Bomber number keeps both "level 3 does not one-shot" and "two new ones kill in one turn"; the first was chosen, and two new Jet Bombers deal 90.
- The Dive Bomber perk (+15% strike against units) is left alone, so a level-3 Dive Bomber still destroys level-1 infantry. That is the reward for the specialization.
- Wider cover was chosen over a second interception per Fighter (a bigger swing: each interception deals 88 to the Bomber) and over a new escort order (a new mechanic).

**Not decided or not done here.**

- A level-3 Jet Fighter's own strike deals exactly 100 to level-1 Mechanised Infantry. Left as it is.
- Evidence and what is still unmeasured: `docs/learnings/2026-12/20-air-counterplay-rules-164.md`.
