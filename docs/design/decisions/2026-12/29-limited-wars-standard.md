# Limited wars is how war works in every game (2026-12-29)

**Decision:** Sam, after playing the beta: "overall, playing the game now and limited wars feels great. please merge into the main game and make it the default once we fix the negotiation ui issues we're working on now."

- **One rule set.** There is no switch and no second capture rule. Every game has occupied cities, settlements, war weariness, coalitions after conquests, and cities that go home when their garrison falls.
- **The old rule is deleted.** Before this, a captured city was its captor's at once, with a garrison that could not leave until Peace.
- **What a capture no longer does by itself:** give the captor the city's yields, host a mission, count as one of the captor's cities for a mission or a great deed, score the VP of an original capital, or eliminate its owner. A Peace does that.

**Known effects he accepted (Sam, 2026-12-30, after the measurements on #4166):**

- **The capitals victory stays as it is.** It is rarer, because a capital counts only once a Peace hands it over. Hard still values storming the last capital as if it won at once. No fix is needed.
- **Normal's many repeat wars are not worked on here.** Separate work replaces Normal with a weaker version of Hard.

**A one-time exception for the recorded human games (Sam, 2026-12-30).** The human bench replays won human games and counts how often the human loses a city by turn 60. It falls under these rules, so the bench says `Gate: FAIL`. The lead asked him about it with the figures, the cause and the downside. He chose "Accept it (Recommended)".

- **Figures he saw:** about 38% to 32% (hybrid) and 32% to 22% (storm), all four games together.
- **Cause:** the deadline from war weariness ends the Rome war around turn 50, before Hard's counter-attack takes a city. The deadline is working as designed.
- **Downside:** an early rush is a bit safer.
- **Limits:** the exception covers this drop only. The bench's checkpoints and Proxy parts must still pass. The gate and its thresholds stay as they are. Future changes to Hard are measured against games played under Limited wars.

**Changed 31 December 2026:** the deadline named above is removed ([decision](31-weariness-never-ends-a-war.md)).

**Supersedes:** "off by default" in `29-limited-wars.md`, "Limited Wars (Beta) only" in `29-occupied-city-garrison-loss.md`, "in Limited Wars (Beta) only" in `29-freed-city-goes-home.md`, and "in Limited wars" in `30-raze-occupied-cities.md` (razing an occupied city is in every game too). The rules themselves stay as decided there.

Issue: #4166.
