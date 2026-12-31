## 2026-12-31: a test that stages conquest points must state their weight

- Conquests are weighed by the conqueror's position (#4506). A staged empire is seldom average: with three teams and a neighbour given 20 extra units, two towns counted 0.6 or 1.2 of their usual points, so tests that expected "one more city crosses the line" failed for a reason that had nothing to do with them.
- Stage old points with `Conquest::plain` (weight 100). For new ones, compare with the stored `weight` or leave enough room: 100 points short of the line, any city crosses it, because the least a city can bring is 100.
- Contact also comes from units standing near each other (`DiplomacyState::knows`), so an "unmet" third empire must be placed far from everybody, or it joins the average.
