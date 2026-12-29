# The game report's charts show during play, and a game can be ended early

2026-12-28, user. A co-op player wanted the charts from the end of the game (Science over time and the rest) while playing, or after ending a game early. Asked whether to add an "end current game" option, charts during play, or both: "lets add a charts button (or toggle?) on the rivals table", "we should include all those end-game stats in the rivals view and make it available during gameplay", "yes build both".

- **Charts during play.** The Rivals table has a Charts button (the phone's Victory race page too). It opens the game report's own charts and statistics up to the last turn: VP, Cities, Territory, Population, Production, Science, Technologies, Gold and Army points for every empire. This replaces the rule of 2026-10-17 that rivals' records stay hidden while play goes on. The agent had suggested holding back Territory, Population, Production and Technologies; the user chose all of them.
- **An empire you have not met stays unknown.** Only its VP is drawn, with no name, as on the Rivals table (agent's reading of the existing contact rule).
- **The timeline and the map replay stay in the report at the end.** They are not statistics, and they name places you may not have seen (agent's reading).
- **End game** sits in the menu above Exit to title. It asks once, ends the game, and opens the game report. Nobody wins by it; a win from before One more turn stands. Exit to title is still how you stop and play on later. Online, only the host can end the game, and every player sees the report instead of being dropped on the title.
- An ended game is not a draw. It reads "Game ended", plays no victory or defeat film, and its record counts as abandoned (a win already recorded before One more turn stays). No field is saved for it: a finished game with neither a winner nor a draw in its chronicle was ended early, so saves keep their shape and `RULES_VERSION` stays.
- The AI empires are not given these records, whether they plan a turn, price a deal or stand in for an absent player. Neither is the advisor.

(#3832)
