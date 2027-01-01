## 2027-01-01: A late city charge needs an explicit empty path (#5157)

- In the city assault forecast, a missing route lets core assume immediate contact. An empty path excludes that charge. A selected Spearman three steps from contact was counted even though only its neighbour attacked.
- The city plan also calculated each route independently. If one unit detoured around an adjacent attacker, a later unit could use that same approach in the forecast and be dropped instead of rerouted.
- On e222547102, 65 of 1,800 seeded assaults counted a late selected attacker and four omitted an arriving attacker. Share the field forecast’s unit-order planning and compare garrison health with the played turn for both hovered and queued attacks.
