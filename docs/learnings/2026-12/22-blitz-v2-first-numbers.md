## 2026-12-22: Blitz v2, first numbers

- Setup: `legatum-sim --blitz --games 200 --seed 81001 --players 4 --map-size small --difficulty hard --random-all-factions`, target 4 VP, faction goals off. One seed block, also used while tuning: not held-out evidence.
- 5 of 200 games ended at the target before turn 30; the best empire ended on 1.87 VP on average; 42% tied on VP, so score decided them. 1.12 captures a game, at least one in 57% of games.
- Attacking now pays: an empire with one capture won 41%, with none 21%. In the first Blitz captures did not raise the win rate.
- The leader at turn 20 won 45% (the first Blitz: about 60%).
- By faction: Egypt 50%, Inca 41%, Russia 32%, Rome 31%, India 29%, Sparta 28%, Aztecs 21%, Mongols 20%, Athens 19%, Byzantium 18%, Celts 18%, Switzerland 11%, Germany 11% (49 to 75 seats each, so roughly plus or minus 12 points).
- Faction goals are paced for 300 turns. In a 30-turn game they are either free (Athens, the Celts) or out of reach, so they decided the winner.
- Charging more for world wonders (70% and 100% of the price instead of 40%) did not bring Egypt down clearly (50% and 43%) and left more ties. Dropped.
- A text replace that matches nothing fails silently: a run "at 4 VP" still used 6 because the constant's type differed from the pattern. Check `rule_experiments` in the report's `meta.first_setup` before reading a sim.
