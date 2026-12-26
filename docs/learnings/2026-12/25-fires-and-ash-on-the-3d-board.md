## 2026-12-25: A burning town and a pillaged work on the 3D board

- No model is stored burnt. The shader blackens the paint, so every town and work can burn at no cost in models.
- **The page and the renderer throw the same dice.** The page draws flames and smoke (`drawTownFires`), and `towns::fires` blackens the roofs under them. Whoever changes the dice or their two distances changes both.
- Small fires, black roofs and a dark plume read as "hurt". One tall flame looks like a cartoon. Light from the fires belongs on walls: on roofs and streets it looks like lava.
- A plume must stay inside `townFiresBox`, which is all that a frame of small repaints covers, and whatever draws there must set its own transform. Half the pictures once had no fire, and no test noticed.
- A remembered town or work stays as the seat last saw it.
