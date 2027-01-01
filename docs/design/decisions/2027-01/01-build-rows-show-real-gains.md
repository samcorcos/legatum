## 2027-01-01: every build row says what the building really adds to that city (#4777)

- **The maintainer (2026-12-31):** "One of the failures of Civilization is there'll be these random mechanics … it's like a 20%
  boost to your flim flam. … Does this mean I get more gold?" #4755 answered it for Indian cities that lose yields to
  corruption. This does the same for the build list of every city.
- **Decision:** a building's row shows the city's yields with the building less its yields without it, worked out by the engine
  (`view.rs::building_gains`). The app only words the number, in one place (`app/src/buildingGain.ts::buildingText`), for the
  row, its details and the advisor.
  - A row whose listed yields are right looks as it did before.
  - Locked rows show the same number, so a player can plan for it.
  - Roadworks says about how much Food a turn sharing would add across the empire at today's harvest, in place of the
    percentage. Sharing pays out fractions of a Food in rotation, so this is the average over ten turns, rounded down. When it
    is less than 1 the details give no amount. For the Mongols it counts the Silk Road's Gold when the new roads would open it.
  - Upgrade Walls gives health in points, and the most that upgrades can bring.
- **What the number leaves out, and why:**
  - **A running project.** Building the building stops the project, so what the project would make of it never arrives. The
    number is for the city with nothing being built.
  - **A governor's boost.** In a province it speeds up only what the governor picked, not a build the player picks instead.
  - **Food sharing by road.** The city can keep less Food than it gains. The row gives the Food before sharing and says so.
  - **What Egypt does with its Food.** The number is Food. While the city builds, its people eat first and only the surplus
    becomes build progress, so a hungry city gets some of each: at 13 population, 6 more Food can be 2 Food and 4 build
    progress. The row says "+6 Food. Surplus Food builds".
  - **Unexplored land.** The road forecast counts explored land only. A better forecast would tell the player where a rival's
    roads are.
- **Comparisons between peoples stay in listed values** ("Athens Markets make 2 Gold less than other Markets"). A city's own
  number depends on its technologies, so it can't stand in for a people's.
- **Rows that keep the listed yields,** because no number can be promised:
  - A building whose lower tier is missing (a University without a Library): the two would be counted as one.
  - World wonders and landmarks: the result depends on the tile the player picks.
  - Every building that makes yields, in a city that is resisting, occupied, held by an occupation or being razed, and in
    every city of an empire that is building the Royal Tomb: the city doesn't keep its yields there.
- **How we know the numbers are right:** `crates/wasm/tests/building_gains.rs` plays real saved games with Industry on, as in
  every new game, one turn with and without each building, for every people, and compares the result with the row. New roads
  are played for ten turns. `app/src/ui/buildRows.wasm.test.tsx` reads the text of every building row, for every people, and
  compares it with the engine's number.
- **Cost:** a person's view of a late game (turns 282 and 292) goes from 5.7 ms to 6.3 ms in native code. An AI's views carry none of
  this and take as long as before: its own turn (`ViewDetail::Decisions`) 1.9 ms, and its deals and search (`ai_view`) 5.6 ms.
- **No rule changed.**
