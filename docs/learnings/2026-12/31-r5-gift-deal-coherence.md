# Round 5 Lane 3: gifts, paying for Peace and offers that will be refused

**2026-12-31, [#3937](https://github.com/samcorcos/legatum/issues/3937).** AI only (`crates/ai/src/deals.rs`, `diplomacy.rs`, `plan.rs`, tests and docs): no `crates/core` change and no `RULES_VERSION` bump. No existing test was edited. The rules are in `.claude/skills/legatum-rules/references/diplomacy.md`.

## What shipped and what didn't

| Group | Rule | Result |
| --- | --- | --- |
| P+Q | Pay for Peace only when the rival is really beating us, in our offers, our replies and our quotes | Shipped |
| G | Avoid recipients fighting an ally when we decide, and exclude Subsidies that our forecast declarations would invalidate. Pay the least army plus Gold first | Shipped |
| T+A | Hold back purchase and Alliance offers that will be refused | Shipped |
| F | Open borders with neighbours on the way to an empire that is counting down to victory | **Dropped** in discovery |
| B | Close Open Borders only on a partner within 7 hexes | **Dropped** in confirmation |

- **F** (60 games, F alone against no change): Wars after such passage 1 → 10, cities lost to a former partner within 10 turns of closing 2 → 7. With the other rules it broke no more victory holds.
- **B** (120 games, all groups with B against no change): it halved Open Borders that ended within 3 turns (138 → 72), but cities lost to a former partner within 10 turns of closing went 3 → 5. The rule set beforehand was "no more than control". Without B the count is 3. Five against three may be chance. Two of the same losses (seeds 2393099 and 2393159) also happen without B, so a retest needs more games.

## Confirmation: 120 games an arm, seeds 2393061–2393180

| Measure | Before | After (P+Q, G, T+A) |
| --- | --- | --- |
| Mission payments to an ally's enemy, as known when deciding | 39 | 0 |
| Same, after Wars declared by others that turn | 33 | 2 (69g) |
| Subsidies cancelled by our own side's War that turn | 15 | 0 |
| Mission Gold to the two lowest-ranked tiers | 12.6% | 12.9% |
| Gift and Subsidy missions completed per game | 3.03 | 3.18 |
| Peace paid by a declarer above 70% balance with no city falling | 11 | 0 |
| Peaces per 100 War-turns | 6.02 | 6.12 |
| Alliance offers accepted | 10.9% | 13.0% |
| Trade offers accepted | 6.5% | 20.0% |
| Alliances signed | 795 | 779 |
| Trades signed | 1,740 | 2,098 |
| Gold in trades | 127,282 | 155,701 |

The tier share misses its target of "no higher than before" and is far under its stop at 1.5 times. In the same positions the old ranking would have sent 12.5% there.

## Exploits

Tribute to exploit #3 (an ally that sends one unit to a War) fell on every seed set, and wins did not rise significantly.

| Seeds | Tribute to #3 | Paid by the larger army, no city falling |
| --- | --- | --- |
| 2300001–2300024, frozen AI `6276e4be3b` | 4,232g → 1,363g | 37 → 0 |
| 2393201–2393248, current AI | 5,390g → 2,710g | 62 → 2 |

The 2 left were weaker when they quoted the price and honoured it a turn later.

**One stop rule failed, and the campaign lead accepted it** because the ratio is this noisy at 24 games and the 48 new seeds pass. Unpaid Gold (aid plus mission Gold) per Alliance, against an honest player on the frozen seeds, had to stay at or below 1.25 times:

| | #1 (ally who never fights) | #3 |
| --- | --- | --- |
| Frozen, no change | 1.04 | 0.78 |
| Frozen, G alone | 0.79 | 0.52 |
| Frozen, P+Q and T+A | 1.05 | 0.50 |
| Frozen, all three | **2.10** | **1.89** |
| 48 new seeds, no change | 0.54 | 0.26 |
| 48 new seeds, all three | 0.58 | 0.48 |

No single group causes it. The honest player's own figure fell from 49.0g to 32.1g, while #1 rose from 51.0g to 67.3g and #3 from 38.3g to 60.6g. Mission Gold comes in payments of hundreds, so 24 games can't settle this ratio: the unchanged AI gives 1.69 on the first 12 seeds and 0.70 on the other 12. On the new seeds #3's Gold per Alliance also rose, from 21.4g to 28.7g. **These rules don't close the gift exploits.**

## Strength and speed

The confirmation, head-to-head and turn times were measured before two review fixes (the seen city and the coalition target's allies). The exploit tables and `human_bench.py` were rerun after them.

- [Run 53040794677](https://github.com/samcorcos/legatum/actions/runs/53040794677), 1,200 paired seeds (2,400 games), rules on for half the peoples and then the other half: 1,222 wins on, 1,178 off, +0.61 points per seat (95% range −0.39 to +1.61). It passes the limit of −1.50. It doesn't show a gain.
- `human_bench.py --mode all`: `Gate: PASS`.
- AI turn time in 17,985 identical positions: median 3.4% lower.

## Lessons

- **Measure an AI rule in the view the simulator builds.** `ai_view` gave different decisions from `player_view_cached` with `ViewDetail::Decisions`, and recorded games didn't replay until the harness used the second.
- **Time two versions on the same position.** Between whole games, the same comparison gave anything from −5% to +5%.
- **A coalition declares War before gifts arrive.** A Subsidy counted only against that enemy is lost, so `coalition_wars_due` predicts the declaration from the public coalition figures, and core's `new_wars` preview adds the allies that join the target. Once launched, the coalition's `parts` are empty: read `members` instead.
- **A price must not depend on what the other side can't see.** The first version excused a falling city with `city_falling_to`, which counts our own defenders. In review, moving a hidden Spearman from 3 to 2 hexes from the city changed the price from 165g to 0g. Replies and quotes now use `city_in_seen_danger`: a failing city with an enemy soldier that both sides can see. Our own offers still use `city_falling_to`, because sending one is our choice.
- **A fresh reply can honour last turn's price.** Compare replies with quotes only when the offer is 2 or more turns old, or allow for that turn.
- **Check a rule set again without the group you drop.** The groups interact: each half of the final set passes the frozen Gold ratio, and together they fail it.
