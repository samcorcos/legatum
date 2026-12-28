# Industry (Beta): Microchips direction, and reveals separate from units

**Date:** 2026-12-28
**Decided by:** Sam, reviewing the three-model consensus on [#3766](https://github.com/samcorcos/legatum/issues/3766). Where they differ, this replaces that consensus. Not built yet: it follows the #3691 playtest.

## Decided

1. **A strategic resource and the units that use it are always on separate techs.** Sharing a tech makes that tech the obvious pick and removes the choice. This reopens the principle closed in [#2224](https://github.com/samcorcos/legatum/issues/2224).
2. **Microchips get their own tech.** The Chip Fab is not unlocked by Jet Engines.
3. **Chip Fab recipe: `1 Machines + 1 Oil + 1 Silicon → 2 Microchips`.** The Oil stands for energy, on top of the Oil already inside Machines.
4. **Jet Fighter, Stealth Fighter and Rocket Artillery use Microchips**, not Machines or Munitions. The consensus already had Jet Bomber, Combat Drone, Autonomous Armour and Stealth Bomber on Microchips.
5. **Germany gets no Silicon exception.** Its normal doubled deposits apply, even if that gives it a lot.

6. **Steel, Munitions, Machines and Microchips can all be traded,** and the AI values them properly in negotiations. This replaces the consensus's "raw Silicon only" and #3691's later "Steel-only Lend-Lease".
7. **An empire without Silicon may have no answer to a Stealth Bomber.** Only a Stealth Fighter can intercept one. That is how it works in real life, and it is a reason to trade.

## Direction, numbers not settled

**Recursive AI can be researched again and again.** Each time adds Production to the whole empire (Sam suggested 5% or 10%) and uses one more Microchip, so every step competes with a weapon. One chip per city was rejected: there will not be that many chips. The endless option that needs no chips already exists: after the last technology, half of Science becomes Gold, Food or Production.

## Still open

- Recursive AI's size and Science cost per step, and what it gives Egypt, which has no Production.
- The chip tech's name (Semiconductors proposed), place and cost.

The wider rethink of the tree, including the Gunpowder and Combustion fixes, is [#3784](https://github.com/samcorcos/legatum/issues/3784).

## Known consequences

- Techs that break rule 1 today: Gunpowder (Niter; Musketman, Arquebusier), Combustion (Oil; Early Tank), Autonomous Systems (Silicon; Combat Drone, Autonomous Armour).
- Every Modern unit then needs Oil, its own or inside traded goods. An empire without it holds with World War units on Munitions and Steel.
