# The command bar answers questions about your game

User, 28 December 2026: “What if we just made the command bar fully interactive with questions as well?” The example was a question a new player had just asked aloud: “what units are good for attacking cities?” The answer should name the rule (units with Siege), what that means with the player's current technology, and where to click. “It's your friend helping you learn the game.”

- **One place to ask.** ⌘K (Ctrl+K) takes a question as well as the name of a place. The city panel's “How can I improve production here?” link (27 December, [issue 3447](https://github.com/samcorcos/legatum/issues/3447)) becomes an **Ask a question** button that opens the bar with that city's questions first. Other panels get no question links of their own. A phone has no ⌘K, so its city page has the same button and its menu has a row; there the bar only answers questions.
- **Answers read the player's own game.** Each question in `app/src/ui/ask/questions.ts` is written in advance, and its answer is worked out from the player's view and this turn's orders. It names a unit, a city or a price the player can check. It never uses anything the player can't see.
- **Show me.** An answer can open the place it names and ring the control, like the advisor. It never gives an order, so the rule from [the command bar](27-command-bar.md) holds.
- **Follow-ups.** Each answer offers the questions that usually come next.
- **No answer.** The bar says it doesn't know that one and offers questions it can answer. Enter never picks one of them unasked.
- **Facts, not forecasts of its own.** An answer says what is so now, what a thing costs and what the player can do. It never works out which city gets the last Iron or what a waiting queue will start: core settles that when the turn ends, and a second copy of its rules in the bar kept getting it wrong.

This replaces the 27 December choice to keep the production explanation as a closed line in the panel. The explanation is the same, still works with the advisor off, and is one click away.

Typed questions will also go to a small hosted model (Claude Haiku), at the user's request. That is a separate change with its own consent and limits. The answers above are what it falls back to.
