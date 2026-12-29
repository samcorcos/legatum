## 2026-12-28: a technology left out of one mode still counts as known

- Industry (Beta) and Standard share one `TechId` enum but have different trees (#3784). Each empire starts knowing the technologies its own tree leaves out, the way a faction already knows the ones it skips, so eras, prerequisites and saves need no special case.
- The catch: `player.techs.len()` then rises by five in Standard. It feeds the score, the leader ranking (`scoring::advancement`), the history graph and the simulator's reports. Count with `eras::known_count(rules, &techs)`, never `techs.len()`.
- Tests that take "the first 30 technologies" by position shift when an id is inserted. In the app, `TECHS` is Standard's tree and `treeTechs(industry)` the current game's; use those, not the raw id order.
- To show Standard is unchanged, compare the regenerated mixed AI tapes' orders turn by turn: the state hashes move (new ids in the state), the orders must not.
