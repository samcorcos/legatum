# 2026-12-30: On the 3D map a rider and his horse fall toward the player (Refs #3745)

- A mounted unit's pack may have two falls, `fall` (to his right) and `fall-left`. The game plays the one that lands him on the side toward the
  player. It chooses once, as he dies, by the way he faces on the screen, so a turned table is allowed for.
- Why: with one fall, blind viewers preferred it when it came toward them (8 to 4 and 6 to 2 against the old one) and preferred the old one
  when it went away from them (4 to 7 and 3 to 5). Seen from behind, a horse that lies on its side still looks as if it stands.
- Three blind panels, each with one judge from Codex and one from Gemini. The first is the one above. The second had two falls: it won facing E and NE
  (8 of 8 answers) and W (4 of 4), and split facing SW (Codex for it, Gemini against it in both units, 4 to 6). The fall to the left was changed
  once, and the third panel preferred it facing W and SW (8 of 8).
- Two players whose tables are turned differently may see different sides. It is only a picture: no rule and no saved game reads it.
- Now for the Cuirassier and the Keshig. The Cataphract and the Knight have the same fault and follow. A pack with one fall plays it.
- The Horseman differs. His fall to the right has a lower horse, with bent legs and its tail down, and both judges preferred it facing E, SE and NE
  (6 of 6 answers). A new fall to his left did not pass. In the first panel for it one judge preferred the older fall facing SW and NW. It was
  changed once, so that he took his spear over with him. Then both preferred it facing W and SW, but one preferred the older fall facing NW,
  by 6 to 4. The rule set before the scores allowed no loss of more than 1. So facing W, SW and NW he keeps the older fall, away from the
  player. His pack holds it as `fall-left`, so no code has to know.
