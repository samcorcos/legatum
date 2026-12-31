# Industry (Beta): Microchips direction, and reveals separate from units

**Date:** 2026-12-28
**Decided by:** Sam, reviewing the three-model consensus on [#3766](https://github.com/samcorcos/legatum/issues/3766). Where they differ, this replaces that consensus. Not built yet: it follows the #3691 playtest. Until then the unit materials in [the material chains decision](28-industry-composable-material-chains.md) stand. After it, this file replaces them for jets, Rocket Artillery, Combat Drone, Autonomous Armour and Stealth aircraft.

## Decided

1. **A strategic resource and the units that use it are always on separate techs.** Sharing a tech makes that tech the obvious pick and removes the choice. This reopens the principle closed in [#2224](https://github.com/samcorcos/legatum/issues/2224).
2. **Microchips get their own tech, Semiconductors.** It reveals Silicon and unlocks the Chip Fab. Jet Engines does neither.
3. **Chip Fab recipe: `1 Machines + 1 Oil + 1 Silicon → 2 Microchips`.** The Oil stands for energy, on top of the Oil already inside Machines.
4. **Jet Fighter, Stealth Fighter and Rocket Artillery use Microchips**, not Machines or Munitions. The consensus already had Jet Bomber, Combat Drone, Autonomous Armour and Stealth Bomber on Microchips.
5. **Germany gets no Silicon exception.** Its normal doubled deposits apply, even if that gives it a lot.
6. **Steel, Munitions, Machines and Microchips can all be traded,** and the AI values them properly in negotiations. This replaces the consensus's "raw Silicon only" and #3691's later "Steel-only Lend-Lease".
7. **An empire without Silicon may have no answer to a Stealth Bomber.** Only a Stealth Fighter can intercept one. That is how it works in real life, and it is a reason to trade.
8. **Recursive AI can be researched again and again.** Each time adds 10% Production to the whole empire and uses one more Microchip, so every step competes with a weapon. One chip per city was rejected: there will not be that many chips.
9. **Converting Science is the endless option without chips.** Today's rule is good enough: once every technology is known, half of Science becomes Gold, Food or Production.
10. **A new tech needs the same historical weight as the rest of the tree.** Caterpillar Tracks was rejected on those grounds. **Automobile** unlocks the Early Tank instead.
11. **No Computers tech.** Semiconductors covers it. The proposed +25% Science in cities with a Research Lab would come too late to pay back in most games.
12. **Three techs are cut for lack of historical weight:** Composite Armour, Heavy Ordnance and Military Engineering. What they unlock moves to other techs.
13. **Three techs are added because a student of history would miss them:** Scientific Method, Penicillin and Nuclear Fission.
14. **Nuclear Fission is power, not weapons, for now.** With nuclear power, an empire no longer needs Oil for energy: Chip Fabs drop their extra Oil. Machines still need Oil. This replaces the October 2026 decision to have nothing nuclear. Sam wants nuclear weapons eventually, but not in this iteration.
15. **No Uranium for now.** It can come later. Until then nuclear power comes from the tech, with no power plant to build.
16. **The new tree is for Industry only for now.** Industry will almost certainly be merged into the main game after more testing, but the two stay as separate as possible until then. Standard keeps today's tree.

## Still open

- ~~The Science cost of each Recursive AI step, and what a step gives Egypt, which has no Production.~~ Settled in [31-recursive-ai-again.md](31-recursive-ai-again.md).
- Semiconductors' cost and place in Modern.

The wider rethink of the tree, including the Gunpowder and Combustion fixes, is [#3784](https://github.com/samcorcos/legatum/issues/3784).

## Known consequences

- Techs that break rule 1 today: Gunpowder (Niter; Musketman, Arquebusier), Combustion (Oil; Early Tank), Autonomous Systems (Silicon; Combat Drone, Autonomous Armour).
- Every Modern unit then needs Oil, its own or inside traded goods. An empire without it holds with World War units on Munitions and Steel.
