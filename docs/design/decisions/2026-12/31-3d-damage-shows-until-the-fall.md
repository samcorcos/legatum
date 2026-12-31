## 2026-12-31: On the 3D map a besieged city looks worse all the way to its fall

**Decision (lead, #4539):** a city on the 3D map smokes once it has lost more than 2% of its health. One roof burns past 35% lost, two past
65% and three past 90%.

**Why:** the second fire came at 50% and the third only at 0 health. A city with 1 health left looked the same as one at
half health, so the second half of a siege showed no progress.

- The steps follow the health this seat last saw, which its health bar also shows. They tell nothing new, and a remembered city keeps the
  look it was left with.
- The fires themselves are unchanged. Broken walls and roofless houses would be new models and are not part of this.
- The 2D map keeps its own steps.
