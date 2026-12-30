**Every win needs a fight (#4191, 2026-12-30).**

On at every level, with no gene. The AI no longer counts a win for a team that has never fought a rival: no VP hold (`winchance.rs::hold_chances`), no last-capital win in its win chance or its settlements (`settlement.rs::last_capital`), no chance at all as the last team left, and no winning price for walking into the last rival capital at 0 HP (`capitals.rs::capital_race_vp`). Nothing yet makes an AI start a fight in order to become able to win.

Paired Hard games with the rule, before the review fixes: 0 of 1,000 six-player endings changed. In 500 duels, 5 turn-limit wins became draws, because neither AI had fought in 500 turns. The settlement, 0 HP and last-team changes came later and their effect on balance is unmeasured (no balance simulations for now, the maintainer, 2026-12-30). [Results](https://github.com/samcorcos/legatum/pull/4307#issuecomment-8227779033).
