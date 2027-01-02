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

**The target (Sam, 2027-01-01): every era lasts about 30 turns.** That is long enough to build or upgrade an army, attack, and finish the war in the same era. In the same game, each technology should arrive near the year it really did. The two agree because the calendar (`crates/core/src/calendar.json`) gives every era 30 turns. It is a target to steer by. No rule enforces it.

**The Ancient era can last 60 turns** ([Sam, 2027-01-02](decisions/2027-01/02-ancient-era-sixty-turns.md)), counted from turn 1 until the game announces the Classical Age. The tables below measure the median technology instead, where Ancient lasts about 28 turns. He called today's pace "pretty much on target", so don't raise Ancient costs to reach 60 in the tables.

- **Era length** is the gap between the median turn an empire learns one era's technologies and the median turn it learns the next era's. 25 to 35 turns is on target. Don't use the era label on screen: it waits for the last technology of an era, so it can stand still and then jump two eras.
- **Technology dates:** the median empire should learn a technology within 20 turns of the turn the calendar shows its real year. `crates/core/src/calendar.rs` holds the years (`tech_real_year`). A technology older than its own era, such as Code of Laws, will always look late.
- **Rushing:** a player may get one era (30 turns) ahead by giving something up, never two. Nobody should reach tanks in the Renaissance.
- **Who to measure:** finished games between a person and Normal AI empires come first, because people get much more Science than the AI does. Check AI games beside them. As Normal improves, the two should meet.
- **How to act:** costs and prerequisites are how we tune the pace. Change them only on 30 or more finished games with the current rules, or on a simulation for the AI side. A change that adds Science or makes technologies cheaper must say what it does to era length.

### Games people finished

`python3 tools/games/era_pace.py` on 2027-01-01: 103 games of 100 turns or more, started in the last four weeks. Most were played before the new technology tree of 2026-12-28.

| Era | Middle turn, people | Middle turn, Normal AI | Target | Turns to the next era, people | Turns to the next era, AI |
| --- | --- | --- | --- | --- | --- |
| Ancient | 21 | 23 | 15 | 28 | 30 |
| Classical | 50 | 54 | 45 | 32 | 31 |
| Medieval | 82 | 85 | 75 | 22, short | 16, short |
| Renaissance | 102 | 101 | 105 | 30 | 37, long |
| Industrial | 132 | 139 | 135 | 30 | 20, short |
| Machine Age | 161 | 158 | 165 | 28 | 44, long |
| Electronic Age | 188 | 201 | 195 | 25 | 18, short |
| Modern | 210 | 218 | 225 | 23, short | 30 |
| Future | 236 | 241 | 255 | | |

The median person is close to the target. The later eras do get shorter, from about 30 turns to 23. Fast winners are well ahead of this table.

### Games between AI empires

Measured on 2027-01-01 over 960 games between six Normal AI empires, by the turn the median empire learned it, before and after [the change to costs and prerequisites](decisions/2026-12/31-technology-dates.md). Years use the calendar with 30 turns for every era:

| Technology | Turn before | Turn now | Due | Gap | Year now | In history |
| --- | --- | --- | --- | --- | --- | --- |
| Iron Working | 42 | 42 | 28 | 14 late | 401 BC | 1200 BC |
| Code of Laws | 80 | 69 | 23 | 46 late | 770 | About 1750 BC |
| Printing Press | 112 | 112 | 93 | 19 late | 1656 | 1440 |
| Steam Power | 168 | 144 | 124 | 20 late | 1854 | 1769, Watt |
| Combustion | 138 | 149 | 149 | on time | 1875 | 1876 |
| Automobile | 160 | 158 | 155 | on time | 1889 | 1886 |
| Flight | 143 | 162 | 170 | 8 early | 1893 | 1903 |
| Railways | 171 | 171 | 137 | 34 late | 1903 | 1825 |
| Electricity | 176 | 176 | 150 | 26 late | 1909 | 1879 |
| Assembly Line | 186 | 186 | 179 | 7 late | 1921 | 1913 |
| Semiconductors | 196 | 195 | 208 | 13 early | 1932 | 1947 |
| Jet Engines | 202 | 202 | 201 | on time | 1940 | 1939 |
| Armoured Warfare | 213 | 209 | 182 | 27 late | 1948 | 1916 |
| Penicillin | 224 | 222 | 192 | 30 late | 1974 | 1928 |

The late ones are technologies AI empires leave until they need them.

## Exceptions we chose

- **Mining comes after Bronze Working.** People mined flint, and [copper by the 5th millennium BC](https://en.wikipedia.org/wiki/Rudna_Glava), long before bronze. In the game Mining stands for the search for iron ore, and Bronze Working stays open on turn 1 because it unlocks the Workshop (#5289).
- **Steel comes with Iron Working.** Smiths did make steel in small amounts in antiquity. The game uses one good for all of it, because one more material would add work and no new decision.
- **Coal is a single fuel.** Charcoal made most iron before 1709. Charging wood would be tedious.
- **Haber–Bosch comes with Mass Mobilisation,** because war is what spread it.
- **No Nuclear Fission for now.** It returns with nuclear weapons, in a beta ([#4767](https://github.com/samcorcos/legatum/issues/4767)).
- **Peoples from different centuries share a map.** That is the premise. Their units and buildings still arrive in historical order.
- **The Future era is a guess.** It may extend what exists today. It may not invent new physics.

## Questions to ask of a request

1. When did this begin to change lives, and does it arrive within 20 turns of then in an average game? Do the eras around it still last about 30 turns?
2. What did it need first? Does the game ask for those things?
3. Was its effect wide or narrow? Is its bonus wide or narrow to match?
4. What was it made from? Is the recipe a combination of those things?
5. If it departs from history, does the player gain a better decision for it? A simplification is fine. A false claim about history is not.
6. Can a player reach the materials before the building that uses them opens?

If an answer is no, say so before building, and ask whether that is intended.
