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
- **When Enter waits for a pick:** finding is generous, doing is not. Enter gives an order or runs a menu action only when its own
  name was typed ("skip", "end turn") and no other begins so. Reached any other way ("how do I quit?", "buy spearman" for
  Cancel buying Spearman, "pause" while paused), the player moves to the row first. Leaving a game, stopping a build and
  changing the queue always wait for that.
