## 2027-01-01: every build row says what the building really adds to that city (#4777)

- **The maintainer (2026-12-31):** "One of the failures of Civilization is there'll be these random mechanics … it's like a 20%
  boost to your flim flam. … Does this mean I get more gold?" #4755 answered it for Indian cities that lose yields to
  corruption. This does the same for the build list of every city.
- **Decision:** a building's row shows the city's yields with the building less its yields without it, worked out by the engine
  (`view.rs::building_gains`). The app only words the number.
  - A row whose listed yields are right looks as it did before.
  - Locked rows show the same number, so a player can plan for it.
  - Roadworks says about how much Food sharing would add across the empire at today's harvest, in place of the percentage. For
    the Mongols it counts the Silk Road's Gold when the new roads would open it.
  - Upgrade Walls gives health in points, and the most that upgrades can bring.
- **What the number leaves out, and why:**
  - **A running project.** Building the building stops the project, so what the project would make of it never arrives. The
    number is for the city with nothing being built.
  - **A governor's boost.** In a province it speeds up only what the governor picked, not a build the player picks instead.
  - **Food sharing by road.** The city can keep less Food than it gains. The row gives the Food before sharing and says so.
  - **What Egypt does with its Food.** It feeds an idle city and becomes build progress in a busy one, so the row says "Food
    (or build progress)".
  - **Unexplored land.** The road forecast uses only tiles the empire has explored. A better forecast would tell the player
    where a rival's roads are.
- **Rows that keep the listed yields,** because no number can be promised:
  - A building whose lower tier is missing (a University without a Library): the two would be counted as one.
  - World wonders and landmarks: the result depends on the tile the player picks.
  - Every building that makes yields, in a city that is resisting, occupied, held by an occupation or being razed, and in
    every city of an empire that is building the Royal Tomb: the city doesn't keep its yields there.
- **How we know the numbers are right:** `crates/wasm/tests/building_gains.rs` plays real saved games one turn with and without
  each building, for every people, and compares the result with the row.
- **Cost:** building a person's view of a late game (turns 282 to 292, 6 to 23 cities) goes from about 4.9 ms to 5.7 ms in
  native code. The view an AI turn uses (`ViewDetail::Decisions`) carries none of this and takes as long as before.
- **No rule changed.**
