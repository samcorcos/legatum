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
  3. The row of any building that makes yields shows this city's number, marked "here", when it differs from the listed one.
     Corruption, decadence, natural wonders and technologies can all change it.
- **Where the numbers come from:** the engine works out the city's yields twice, with and without the building, or with and
  without corruption (`economy.rs::YieldForecast`). The app never repeats a formula. The two parts of the Office's gain
  always add up to the change in the city's yields. Food that roads then share between cities is a separate line.
- **What the number assumes:** the city as it is today. If it grows, starves or works other tiles that turn, the gain can
  differ slightly.
- **No rule changed.**
