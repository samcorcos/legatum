## 2026-12-28: on the 3D map a country's colour lies lighter on its land (#3607)

- **Decision (art director, delegated by the user):** On the 3D map the wash over a country's land is 0.12, on every kind of land. It was 0.18, as on the 2D map. The border line, its ink edge and the coloured band inside it keep their full strength.
- **Why:** In 3D the wash lies over modelled woods and hills. At 0.18 a strong colour repainted them: Sparta's green woods turned brown, and India's plains, desert and hills all went pink and lost their shape. At 0.08 the land looked best, but deep inside a large empire nobody could tell whose it was. A second reviewer, not told which strength was which, also chose 0.12.
- **Why one strength:** a lighter wash only on woods and hills makes neighbouring hexes of one empire differ, which looks like another owner or like land out of sight.
- **The sea** keeps the wash it had, 0.063 (`27-3d-sea-takes-a-lighter-wash.md`). It is a number of its own now, so a change to the land's leaves it alone.
- **If a pale empire can't be told from open land,** raise the number for all land. No empire gets one of its own.
- The 2D map does not change, nor does the native renderer's 2D map.
- This replaces the rule of 2026-12-23 that the 3D map never draws a fainter tint than 2D on land.
