## 2026-12-31: an open city hides the minimap, the missions and This Turn

- **Decision (the maintainer):** "we should just have fewer things visible at a time." With a city open, "I have basically
  never at any point needed to look at the mini-map when I have the build queue open. So there's no reason to have the
  minimap just push over. It should just disappear." The same goes for other parts of the screen that "take up space for
  consistency": if nothing in them is needed for the decision in front of the player, they hide.
- **What an open city shows now:** the top bar, its own panel, the leader ribbon and the turn button.
- **Chosen by the agent, open to his correction:**
  - The missions card and This Turn hide with the minimap. The city's panel already says which mission its work is for.
  - This Turn stays while it holds a warning (a city under attack, a trade that doesn't arrive, urgent news) or a list the
    player opened. Those can change what a city should build.
  - While a lens with a legend is on (Settle, Pins, Air), its bar and legend stay, because the map still wears its colours.
  - While a unit that can found a city is selected, the lens bar stays in the Default lens too (2027-01-01, #4928). Yields
    and Settle are how its site is chosen, and choosing Default used to remove the bar with the way back. The minimap
    still hides where it did.
  - The leader ribbon stays: the race is always visible (pillar 4).
  - It is the same for a rival's city and for someone who only watches.
  - A selected unit keeps the minimap where it fits under the unit's card, since sending a unit far away is when it is used.
    The tallest card needs about 760 px, so in a window up to 1120 px tall only a Scout's short card keeps it. For the rest
    the minimap hides; it used to slide into the middle of the map.
- **Keys still work:** Y shows yields, M the whole map, N the pins and L the Turn report.
- **Replaces:** the rule that the minimap moves right of an open city or unit panel. Only the lens bar still does, when one of
  the two cases above keeps it.
