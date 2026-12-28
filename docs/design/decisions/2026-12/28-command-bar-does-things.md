## 2026-12-28: the command bar does what a player wants to do (#3703)

- **Decision (user, 2026-12-28):** after searching for "pause": "it should be all the things you want to do". The command bar
  holds actions as well as places and names. This replaces the rule from #3387 that the bar never gives an order.
- **What it does:** ends the turn, pauses or resumes an online game, saves, loads and exits, and gives the selected unit or
  city any order its card offers (Fortify, Found city, Build, Buy).
- **How:** it presses the same button the player would, so each check and confirmation is the same.
- **When it can't be done:** the action is still found, and says why or what to select first. In a game on one screen, "pause"
  says the next turn waits until you end this one.
- **What it never does** (review of #3704): a confirmation is answered where its warning shows, not from the bar. It does not
  undo what is already on; a queued purchase is found as "Cancel buying". It closes when the turn or Ready changes.
- **When Enter waits for a pick:** finding is generous, doing is not. Enter ends the turn or keeps planning, pauses or resumes,
  saves, loads, arms a ping for a teammate, or gives an order from the short list in `commandActions.ts` (`WORDS`: Skip,
  Fortify, Build, Buy and the like), and only when its own name was typed and no other begins so. Every other button is found,
  but the player moves to its row first: leaving a game, a strike's target, a promotion, a province's programme, stopping a
  build, moving or removing a queued item. Switches in Settings are as before.
