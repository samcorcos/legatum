## 2026-12-31: Two AIs must price a payment by one rule, and a search must not skip amounts

- Cause: a winner priced 4 Coal a turn at 420 Gold to the loser, and the loser priced it at 224. Each was
  sensible alone, so the winner never asked for goods the loser would have signed for (#4506).
- What changed: `payment.rs::giving_cost` is the only price of what a payer gives. A rival's hidden needs
  are replaced by what its public stock shows.
- The same review found quotes, counter-offers and live answers each checking legality on their own. They
  drifted apart as soon as something was promised already. `payment.rs::Purse` is now the one test.
- Whoever resolves treaties holds `DiplomacyState` outside `GameState`. A helper that asks
  `state.at_war` there sees no treaties, and takes every ally for an enemy. Pass the treaties in
  (`GameState::at_war_under`).
