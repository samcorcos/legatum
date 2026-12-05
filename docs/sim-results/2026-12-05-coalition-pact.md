# Coalition pact (rules 97): Hard gene `coalition_pact` on vs off

Paired all-Hard runs on the same 440 seeds (`legatum-sim --difficulty hard --players 8 --all-factions --games 440
--seed 77000`, `--ai-params` with `coalition_pact` 1 vs 0; built at the pact branch before the rules-97 renumber, same
engine). 373 of 440 games diverge, so the pact forms and changes play in most games.

| Measure | Pact on | Pact off |
| --- | --- | --- |
| Average length (turns) | 217.7 | 216.2 |
| War starts per game | 16.4 | 14.8 |
| Lead changes per game | 3.99 | 3.99 |
| Sole leader at turn 100 goes on to win | 23.8% (57/239) | 28.7% (68/237) |
| Sole leader at turn 150 goes on to win | 36.9% (108/293) | 38.4% (113/294) |
| Sole leader at turn 200 goes on to win | 54.9% (134/244) | 58.2% (139/239) |
| VP holds broken | 24.3% (171/705) | 28.1% (205/729) |
| Best/worst faction win share | 5.6x (Athens 19.1, Rome 3.4) | 4.9x (Athens 18.0, Rome 3.6) |

Reading: the pact is a modest rubber band. Leaders at turns 100 to 200 convert 2 to 5 points less often, and games get
about 1.6 more wars, with no change in length or lead changes. None of these differences is beyond noise at 440 games
(the turn-100 gap is about 1.2 standard errors). Hold breaks fall by 3.8 points (about 1.6 standard errors): members
already at War when a hold starts do not add a fresh declaration, so the pact does not yet help break holds; worth
watching. The faction ratio moves within noise and stays far from the 1.5x pillar either way. All-Hard self-play cannot
show whether the gene makes Hard stronger against a human; the designer-seat gate needs the recorded games, which are
not in this environment.
