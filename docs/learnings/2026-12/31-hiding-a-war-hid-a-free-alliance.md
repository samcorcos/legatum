## 2026-12-31: Hiding a War also hid that an Alliance was free

- **Cause.** The filter for unmet empires removed the partner's War with an unmet leader and the upkeep waiver that came from it. The AI then priced an Alliance the engine gives for free (#4775). An online guest had the opposite fault: `guest.rs` did not touch the waivers, so they held the enemy's seat.
- **Fix.** The engine leaves the enemy out when it builds the list (`diplomacy.rs`), so no filter has to remember it.
- **Lesson.** When a filter removes a fact, look for the numbers the seat is still shown that depend on it, and keep those without the name.
- **"The screen shows it" has to hold for every seat.** The first version listed the free Alliance for every partner. The Inca are shown no price, and an Alliance that can't be made has none, so there the AI learned of a War that no person could. Test it with two positions a person cannot tell apart.
- **Choosing which enemy to name can leak too.** "The lowest seat" would have named the unmet empire or the known one depending on their seats. Name a known one whenever there is one.
- **Don't invent a War to explain a price.** The first version drew one in each game the search sampled. That changed fronts and turned a duty to defend into a choice. Search accepts the free Alliance without it.
