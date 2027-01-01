# The arc of history

This is the view of history Legatum plays. Read it before adding or moving a technology, material, building, unit or date, and before accepting a request that does.

Sam asked for it on 2026-12-31, so that when a request conflicts with it, someone asks "Are you sure you want to do that?" He can always answer yes. Then the exception is written down here with its reason. The [charters](design-doc.md#principles-charters) and his newest decision win over this page.

Before deciding what belongs on the tree, [record the reasons for the choice](technology-choices.md). Separate the first evidence of use, the point when supply constrained people and the point when adoption changed an economy. Coal, steam, nitrates and semiconductors illustrate the difference.

## What the game claims about history

1. **A few inventions changed almost everything. Most improved one thing.** A technology with a wide effect in history should have a wide effect in the game. The table below says which those are.
2. **An invention needs materials, energy and older inventions together.** Things are made from a combination of inputs, and later things need goods that were made earlier. Steam engines needed iron, coal and good metalwork.
3. **Energy sets how much an economy can do.** Muscle, wood, wind and water came first. Then coal, then oil, with electricity carrying the energy to where it is used. New sources were added to the old ones. The world burned more coal in 2000 than in 1900.
4. **Better tools empty the ground faster.** Pumps and steam opened deeper seams, so a mine gave more each year and lasted fewer years.
5. **Places are unequal.** A few deposits were enormous and most were small. That is a reason to settle, trade and fight.
6. **An invention spreads.** The first to have it gains for a while. Then neighbours copy it, and it gets cheaper to learn.
7. **Knowing how came well before using it widely.** Hero of Alexandria described a steam device around the 1st century. Steam changed the economy after 1712. The game dates a technology by when it began to change lives, not by its first example.
8. **Shortage caused substitution.** Britain turned to coal as wood grew scarce and dear. Germany, cut off from Chilean nitrate in 1914, turned its new ammonia works to explosives and built more. A shortage in the game should have a costly way out.

## The inventions with the widest effect

Economists call these general-purpose technologies. The list follows [Lipsey, Carlaw and Bekar](https://en.wikipedia.org/wiki/General-purpose_technology). Dates are rounded.

| Invention | When it began to change lives | What it changed | In the game |
| --- | --- | --- | --- |
| Farming | from 9000 BC | Permanent towns, larger populations | Irrigation, Farms |
| Writing | 3200 BC | Records, law, long-distance rule | Writing |
| Bronze | 3300 BC | Better tools and weapons, long tin routes | Bronze Working |
| Wheel | 3500 BC | Carts, pottery, later gears | No technology of its own. Roads and Horsemanship stand in for it |
| Iron | 1200 BC | Cheap metal for farmers as well as soldiers | Mining shows it, Iron Working uses it |
| Printing with movable type | 1450 in Europe | Books cheap enough to spread ideas | Printing Press |
| Steam engine | 1712 pumping mines, 1769 Watt | Work without muscle, wind or water. First use: draining coal mines | Steam Power |
| Factory | 1770s | Work gathered in one place around machines | Industrialization |
| Railway | 1825 | Bulk goods carried cheaply over land | Railways |
| Cheap steel | 1856, Bessemer | Rails, ships, tall buildings, guns | Steel is made from Iron Working on. See the exceptions |
| Electricity | 1880s | Power anywhere, light, motors | Electricity |
| Combustion engine | 1876 | Cars, tractors, tanks, aircraft. Made oil a strategic material | Combustion, Automobile |
| Mass production | 1913 | Complicated goods at low prices | Assembly Line |
| Industrial ammonia synthesis | [1913](https://www.basf.com/global/en/who-we-are/history/chronology/1902-1924/1913), much expanded in the war | Food for billions, and explosives without Chile. Norway already made some nitrogen fertilizer with [electric arcs](https://snl.no/Birkeland-Eydes_metode) | Haber–Bosch Plant, at Mass Mobilisation |
| Refrigeration | 1880s for shipped meat | Food carried across oceans, larger cities | Refrigeration |
| Transistor and chip | 1947 and [1958–59](https://www.computerhistory.org/tdih/september/12/) | Computing, then almost everything | Semiconductors |

If one of these gives only a small bonus to one thing, the game understates it. If a narrow invention gives an empire-wide bonus, the game overstates it.

## Materials

| Material | When it mattered | What it went into | Where it came from |
| --- | --- | --- | --- |
| Iron | from 1200 BC | Tools, weapons, later machines and rails | Common. Rich ore was not |
| Coal | Used by [Greek smiths by about 300 BC and by the Romans in Britain](https://en.wikipedia.org/wiki/History_of_coal_mining). World use grew about 59 times from 1800 to 1900 ([data](https://ourworldindata.org/energy-production-consumption)) | Heat, then coke for iron (Darby, 1709), then steam | Large fields in a few countries |
| Niter | From gunpowder until synthetic nitrogen replaced it after the First World War. [Chile's exports](https://encyclopedia.1914-1918-online.net/wp-content/uploads/2023/01/ams/958561/pdf/1914-1918-Online-nitrate-2014-10-08.pdf) passed their prewar level in 1916 | Gunpowder, then fertilizer and high explosives | [Bengal](https://en.banglapedia.org/index.php/Saltpetre), then Chile, which supplied about two thirds of nitrate fertilizer until 1914 |
| Oil | Small before 1900. World use grew about 240 times from 1900 to 2000 ([data](https://ourworldindata.org/energy-production-consumption)) | Fuel for engines, then plastics and fertilizer | A few very large fields. The Middle East holds the largest |
| Silicon | From the 1950s | Chips | The element is everywhere. [Quartz pure enough](https://en.wikipedia.org/wiki/High-purity_quartz) for making chips is rare. That is what a deposit stands for |
| Steel | Small amounts in antiquity, cheap after 1856 | Weapons, then everything | Iron, with charcoal and later coal as fuel and carbon |

**Combinations we use.** Steel is iron and coal. Gunpowder is saltpetre with charcoal and sulphur, and the shot is metal, so Munitions are Niter and Iron. Machines are steel, and coal to work it. Chips are silicon made with precise machines.

## The pace of a game

An average game, as the AI empires play it, should learn each technology near the year it really arrived. `crates/core/src/calendar.rs` holds the dates (`tech_real_year`). Costs are how we tune the pace. A player may rush about one era ahead by giving something up. Nobody should reach tanks in the Renaissance.

Measured on 2027-01-01 over 960 games between six Normal AI empires, by the year the median empire learned it, before and after [the change to costs and prerequisites](decisions/2026-12/31-technology-dates.md):

| Technology | Before | Now | In history | |
| --- | --- | --- | --- | --- |
| Iron Working | 401 BC | 401 BC | 1200 BC | Late |
| Code of Laws | 1100 | 770 | About 1750 BC | Very late |
| Printing Press | 1620 | 1620 | 1440 | Late |
| Steam Power | 1889 | 1820 | 1712 to 1769 | Late, but before Combustion |
| Combustion | 1798 | 1839 | 1876 | A little early |
| Automobile | 1880 | 1872 | 1886 | Good |
| Flight | 1816 | 1882 | 1903 | A little early |
| Railways | 1893 | 1892 | 1825 | Late |
| Electricity | 1898 | 1898 | 1879 | A little late |
| Assembly Line | 1910 | 1909 | 1913 | Good |
| Semiconductors | 1922 | 1921 | 1947 | A little early |
| Jet Engines | 1931 | 1931 | 1939 | Good |
| Armoured Warfare | 1947 | 1942 | 1916 | A little late |
| Penicillin | 1971 | 1966 | 1928 | Late |

The late ones are technologies AI empires leave until they need them.

## Exceptions we chose

- **Steel comes with Iron Working.** Smiths did make steel in small amounts in antiquity. The game uses one good for all of it, because one more material would add work and no new decision.
- **Coal is a single fuel.** Charcoal made most iron before 1709. Charging wood would be tedious.
- **Haber–Bosch comes with Mass Mobilisation,** because war is what spread it.
- **No Nuclear Fission for now.** It returns with nuclear weapons, in a beta ([#4767](https://github.com/samcorcos/legatum/issues/4767)).
- **Peoples from different centuries share a map.** That is the premise. Their units and buildings still arrive in historical order.
- **The Future era is a guess.** It may extend what exists today. It may not invent new physics.

## Questions to ask of a request

1. When did this begin to change lives, and does it arrive near then in an average game?
2. What did it need first? Does the game ask for those things?
3. Was its effect wide or narrow? Is its bonus wide or narrow to match?
4. What was it made from? Is the recipe a combination of those things?
5. If it departs from history, does the player gain a better decision for it? A simplification is fine. A false claim about history is not.
6. Can a player reach the materials before the building that uses them opens?

If an answer is no, say so before building, and ask whether that is intended.
