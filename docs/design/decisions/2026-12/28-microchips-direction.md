# Industry (Beta): Microchips direction, and reveals separate from units

**Date:** 2026-12-28
**Decided by:** Sam, reviewing the three-model consensus on [#3766](https://github.com/samcorcos/legatum/issues/3766). Where they differ, this replaces that consensus. Not built yet: it follows the #3691 playtest. Until then the unit materials in [the material chains decision](28-industry-composable-material-chains.md) stand. After it, this file replaces them for jets, Rocket Artillery, Combat Drone, Autonomous Armour and Stealth aircraft.

## Decided

1. **A strategic resource and the units that use it are always on separate techs.** Sharing a tech makes that tech the obvious pick and removes the choice. This reopens the principle closed in [#2224](https://github.com/samcorcos/legatum/issues/2224).
2. **Microchips get their own tech.** The Chip Fab is not unlocked by Jet Engines.
3. **Chip Fab recipe: `1 Machines + 1 Oil + 1 Silicon → 2 Microchips`.** The Oil stands for energy, on top of the Oil already inside Machines.
4. **Jet Fighter, Stealth Fighter and Rocket Artillery use Microchips**, not Machines or Munitions. The consensus already had Jet Bomber, Combat Drone, Autonomous Armour and Stealth Bomber on Microchips.
5. **Germany gets no Silicon exception.** Its normal doubled deposits apply, even if that gives it a lot.

6. **Steel, Munitions, Machines and Microchips can all be traded,** and the AI values them properly in negotiations. This replaces the consensus's "raw Silicon only" and #3691's later "Steel-only Lend-Lease".
7. **An empire without Silicon may have no answer to a Stealth Bomber.** Only a Stealth Fighter can intercept one. That is how it works in real life, and it is a reason to trade.

8. **Recursive AI does not cost one chip per city.** There will not be that many chips.

## Sam's idea, not decided

**Recursive AI could be researched again and again.** Each time would add Production to the whole empire (he suggested 5% or 10%) and use one more Microchip, so every step competes with a weapon. If so, there must also be an endless research option that needs no chips. Sam has not picked one. A candidate is today's rule: once every technology is known, half of Science becomes Gold, Food or Production.

## Still open

- Whether Recursive AI repeats, its size and Science cost per step, and what it gives Egypt, which has no Production.
- The endless option without chips, and when an empire with no chips can start using it. Today's conversion waits for every technology, Recursive AI included.
- The chip tech's name (Semiconductors proposed), place and cost.

The wider rethink of the tree, including the Gunpowder and Combustion fixes, is [#3784](https://github.com/samcorcos/legatum/issues/3784).

## Known consequences

- Techs that break rule 1 today: Gunpowder (Niter; Musketman, Arquebusier), Combustion (Oil; Early Tank), Autonomous Systems (Silicon; Combat Drone, Autonomous Armour).
- Every Modern unit then needs Oil, its own or inside traded goods. An empire without it holds with World War units on Munitions and Steel.
