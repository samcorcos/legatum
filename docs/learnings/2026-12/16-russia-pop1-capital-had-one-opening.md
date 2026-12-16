# A population-1 Russian capital had one right opening

2026-12-16, from a Russia playtest (#2080, PR #2090).

Russia's Mass Conscription drawback says every land military unit needs a city of population 2 or more. Every capital started at population 1, so Russia's turn 1 offered only a Granary or a Scout. Nothing in the faction design flagged this. It only showed up when a person played the opening.

The lesson: when a drawback adds a population (or other) gate, check what the faction can build on turn 1 under that gate. If only one sensible choice is left, Pillar 10 says to cut the dead turn. Here the cut was the start state (capital at population 2, `FactionRule::RussiaStartPopulation`), not the drawback.

Population 2 also allows a Settler (needs pop >= 2), so the change is a one-time early-expansion strength, not just an unlock. The census and a `russia_start_population` ablation pair decide whether it overshoots. Per Pillar 8, an overshoot is fixed by deepening a drawback.
