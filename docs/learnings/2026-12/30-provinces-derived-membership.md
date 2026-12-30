# Provinces: work out membership from the map, and mark the governor's pick

2026-12-30, #4107.

- **Membership has one writer.** Cities change hands in many places: founding, capture, purchase,
  Peace settlements, burning, relief of an occupied city. The old beta set province fields at each of
  them and missed some. `provinces::reconcile` now compares each empire's lists with the cities it
  holds, and is the only code that moves a city in or out. A new way to gain or lose a city needs no
  province code.
- **The 10% boost needs its own mark.** The production queue cannot tell who chose an item, so
  `City::governor_pick` records what the governor chose, and the boost applies only while the city is
  still making that. Every player order that changes production clears it.
- **An occupied city is in no province.** During a Limited war it still belongs to its first owner's
  lists, which keeps its place if it comes back. Burning it down counts as a conquest; otherwise
  razing would be a way around the War's conquest limit.
