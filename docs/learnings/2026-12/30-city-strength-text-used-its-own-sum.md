# 2026-12-30 — The city strength tooltip used its own sum, and it was wrong after the first eras (#4160)

`format.ts::cityStrengthRule` scaled "2 per population" for the era, rounded it, and the reader multiplied by the population. The engine multiplies first and scales once. At population 20 in the World War era the tooltip's rule gave 40 and the engine counts 48. The tooltip also said "less damage" without the amount.

The tooltip now shows the parts from the engine (`combat.ts::cityStrengthParts`), and `cityStrength.test.ts` checks in all nine eras, and under the rule experiments that change city strength, that they add up to `CityView.strength`. The first version of this fix left the experiments out and showed 12 for a city of strength 0; the reviewer of #4180 found it.

**Lesson:** a breakdown uses the engine's own parts. Text that repeats the arithmetic is only right while the rounding happens to agree, and a test in the first era can't see the difference.
