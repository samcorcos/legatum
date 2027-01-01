# Peace and War while a rival is about to win (R5 Lane 1)

**The AI gives less than half as many free Peaces to an empire that is about to win, and more empires fight a holder. Three targets were missed, including the one for wars between coalition partners, which barely fell (Refs #3937, 2026-12-31, AI only, no rules change).**

- **Weary Peace:** weariness alone no longer signs or offers a Peace that moves no city with an empire one victory point from winning. The exception is a failing city with that empire's soldiers beside it, where both sides can see them.
- **Open offers:** the AI withdraws its own Peace offer when the recipient starts a Hold, or is one point from winning and the AI no longer wants the Peace.
- **Coalition partners:** a new War on a fellow member to take a city or capture a Settler costs 500 plan value. A `Contain` plan doesn't pay this price.
- **Side wars:** while a third empire is about to win, a possible city capture no longer blocks Peace, and the AI's settlement offers ask the enemy for no payment.
- **War on a holder:** an empire that can reach the holder may declare without a siege it can win alone, if a third empire is alive.

The exact conditions are in the [rules reference](../../../../.claude/skills/legatum-rules/references/diplomacy.md).

## Results

The same 180 paired six-player games (seeds `2391001..=2391180`) were played twice. The first run used master `7b96a6ec80`. The second used master `8315a9abd2`, which has cheaper technologies along trade roads and the Round 5 Lane 3 payment rules, and the final version of this change.

| Measure | First run, before | First run, after | Final run, before | Final run, after | Target |
|---|---:|---:|---:|---:|---|
| Holds broken | 11 of 210 (5.2%) | 14 of 207 (6.8%) | 14 of 219 (6.4%) | 23 of 227 (10.1%) | 25% and +8 points: **missed** |
| Free Peaces with an empire one point from winning or closer, giver not about to lose a city | 227 | 100 (−56%) | 315 | 134 (−57%) | −80%: **missed** |
| Of those: giver not in danger, no third empire on a Hold, Peace not wanted by the ordinary judgement | 102 | 6 | 156 | 8 | |
| The same, without givers whose army had collapsed (3 before in each run) | 99 | 6 | 153 | 8 | |
| New wars between coalition members, not a defensive necessity and not on a holder | 10 | 4 | 17 | 15 | none: **missed** |
| Wars on a holder with no damage, kill or diverted units | 82 of 728 (11.3%) | 111 of 785 (14.1%) | 91 of 758 (12.0%) | 101 of 850 (11.9%) | no higher: missed in the first run (+2.8 points, under the stop at +5), met in the final run |
| Empires able to fight the holder but not at War on Hold turn 3 | 100 of 594 (16.8%) | 31 of 629 (4.9%) | 106 of 633 (16.7%) | 52 of 668 (7.8%) | |
| Median game length | 270 turns | 270 turns | 271 turns | 272.5 turns | |

Time per turn changed by +0.1% in the first run and +0.5% in the final run.

Strength, measured on the first run's code only: 2,400 half-roster games (seeds `2395001..=2396200`, [run 53035963454](https://github.com/samcorcos/legatum/actions/runs/53035963454)) gave +0.22 points of win rate per seat, 95% interval −0.29 to +0.72. `human_bench.py --mode all` on the final code: `Gate: PASS`.

## What this does not fix

- **Holds are still rarely broken.** More were broken in both runs, but both missed the target. Lane 3 dropped the planned rule on passage towards a holder (Fix F), because wars after such passage rose from 1 to 10.
- **134 free Peaces with a near-winner remain.** In all but 8 the giver was in danger, a third empire was on a Hold, or the ordinary judgement wanted the Peace.
- **The price on partner wars does little on current master.** The campaign lead accepted the first run's 4 wars (three Campaigns worth more than 500 and one `Contain`) as an exception, and then also accepted the final run's 17 to 15, because the rule is a price of 500 and not a ban (Principle 5). The 15 are: 9 Campaigns and 2 Settler captures worth more than the price, 2 `Contain` plans, and 2 where no plan against the partner was among the AI's three best.
