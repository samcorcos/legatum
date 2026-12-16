# Phone screens are judged on density, and every phone change is toured at phone size

Date: 2026-12-16. Issues 2016, 2040.

**Decision.** After increment 1 of the phone-native plan shipped to TestFlight, the maintainer approved it ("the mobile game UI changes were a huge improvement") and named what is still wrong, starting with the This turn drawer: "still very much feels like it was adapted from desktop. The information density is very low. I almost feel like I would never look at this on a mobile device. It's not really clear what it's telling me right now. I suspect there are probably other places that have this same information density problem." He asked for a thorough audit of every remaining phone screen and for whatever keeps new phone UI from sliding back, "a reviewer that checks to make sure new elements work on mobile, or ... part of the UI design reviewer".

1. Every phone surface must be worth opening: sized to its content, saying what it is about first, one row per thing to act on or learn (a picture, a bold subject and a few words, where). The rule is in `legatum-ui` (phone section).
2. `legatum-ui-reviewer` tours the phone shell at 390×664 and 320×568 on every branch that touches a phone screen and before each release (`tools/ui/phone-tour.mjs`), with density, one bottom surface, one filled button and "desktop in disguise" as checks. No new reviewer: the UI reviewer owns phone screens too, so one rubric covers both.
3. The audit (`docs/design/phone-native/04-audit.md`) orders the remaining increments by how often a player meets each screen: This turn and its report first (issue 2040), then the menu, promotion and unit card, city, research, race and diplomacy, moments, pregame.
4. The turn report on a phone is the This turn sheet's second view, not its own page (`02-spec.md` section 9; the spec edit lands with PR 2041, which builds the sheet).

**Why.** The clear-map floors and unit tests were green while every old surface reached from the shell still drew a desktop panel; only screenshots at phone size showed it. A rule the reviewer checks against screenshots catches it before the maintainer does.
