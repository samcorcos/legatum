## 2026-12-31: a named effect or a percentage says what it is worth in this city (#4755)

- **The maintainer (2026-12-31), on India's Revenue Office halving corruption:** keep it, but players won't know what
  "corruption" is. "One of the failures of Civilization is there'll be these random mechanics … it's like a 20% boost to your
  flim flam. … Does this mean I get more gold?" For a city 12 tiles away with 50% less corruption, "is that one gold? Is that
  20 gold? Does that mean food?" He praised the Civ mod that shows what a policy card is worth to you.
- **Decision:** where a choice is made, an effect is shown as the Food, Production, Gold and Science it gives or takes there,
  before the player pays for it. A percentage or a name alone is not enough.
  1. An Indian city far from the capital says what corruption takes each turn and why. The line is pinned under the city's
     yields, because an idle city opens scrolled to its build list.
  2. The Revenue Office's build row shows its own Gold and what it wins back in this city. Close to the capital it says there
     is no corruption to halve.
  3. In a city that loses yields to corruption, the row of every building that makes yields shows what it really adds there,
     marked "here". When that is nothing the row says so ("No extra Production here") and still says what else the building
     is for, such as linking cities or being needed for the next building.
- **Only where corruption takes something (same day, after review).** Every other city and people keeps
  the listed yields, and the engine does no extra work there. Showing real gains everywhere is #4777.
- **Where the numbers come from:** the engine works out the city's yields with and without the building, and with and
  without corruption (`economy.rs::CorruptCity`). The app never repeats a formula. The two parts of the Office's gain
  always add up to the change in the city's yields.
- **What the number leaves out:**
  - Food is counted before cities on the same roads share it, and the row says so in a city that shares.
  - A road the building would lay can start new Food sharing. That Food is not in the number; the row says the building links
    cities.
  - It is for the city as it is today. If the city grows, starves or works other tiles that turn, the gain can differ.
  - World wonders keep their listed yields.
  - It assumes the city goes on with what it makes now. A building that adds Production adds Food through a running Food
    project, but building it stops that project. So the advice for a starving city counts only the Food a building adds by
    itself, and names no build while the project runs (`foodHelp.ts`).
- **No rule changed.**
