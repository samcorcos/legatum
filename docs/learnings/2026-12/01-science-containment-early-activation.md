# Early Athens pressure can redirect a Hard settler

At Rules 77 (`0b8a7078`), we toggled only `science_containment` in an anonymous turn-30 German player view. Germany saw one nearby Athens city and public totals of six cities and 10 Science. Germany also had 10 Science. The test exercised the city-count proxy before a realized Science lead appeared.

Hard sent the Settler to axial `(1,4)` with the setting off and to `(6,7)` with it on. Both destinations had the same terrain quality and no visible threats. The public site forecast estimated one turn of travel to the first site and three to the second. The view’s order checker accepted every emitted order. In three controls, replacing Athens with Sparta, reducing Athens to two cities and 8 Science, or using Normal difficulty, the entire order list matched with the setting on and off.

This establishes a change in an emitted order in one synthetic position, including a possible travel cost. It does not measure successful settlement, growth delayed, or effects on wars and wins. The [full-game screen](https://github.com/samcorcos/legatum/pull/657) found no clear gain, so keep the setting off while measuring whether this early rerouting pays for itself on paired positions. Track arrival and founding turns alongside rival expansion. [Issue #599](https://github.com/samcorcos/legatum/issues/599)
