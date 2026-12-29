# How provinces are formed, named and shown (2026-12-29)

**Decision:** The maintainer settled most of the points left open in `29-provinces-after-five-cities.md`. Nothing is built yet.

- **Size.** A province holds up to five cities, the same number you run by hand.
- **Joining.** A new city joins the nearest province with room if it is within 6 tiles of a city already in it. Otherwise it starts a new province. Distance decides it, because a new city's borders often touch nothing yet. Cities never move between provinces on their own.
- **On the map.** Provinces get a mark of their own, not shades of the empire's colour, which could be mistaken for another empire. Stripes already mean occupied land. The maintainer suggested something like dots. The exact look is not chosen.
- **Names from history.** A province is named after a real or plausible province of its people, such as the Roman provinces or the Mongol khanates.
- **In the Settler view.** A line such as "Joins Gallia Narbonensis. Its governor will choose what to build." A governor is a word, not a character to manage.
- **Forges.** A province never builds one by itself, because it uses Iron. It asks once for each city that is ready. After a no, it never asks again for that city, though the player can still build one there.
- **No boost for anything the player decides.** Saying yes to a Forge is the player's choice, so it builds at normal speed.
- **Losing one of your five.** Once the loss is settled, by Peace or because the city was destroyed, the game offers to bring a nearby province city under your own control. It lists the bordering cities with their figures, largest first. The player picks one or says no.

**Why:** One number to remember, and one question at a time. The boost rewards handing work over, so it never pays for a choice the player made.

**Supersedes:** the matching open points in `29-provinces-after-five-cities.md`.

Issue/PR: #4107.
