# An online guest's browser is not sent what its screens hide about unmet empires (2026-12-31)

**Decision:** The host of an online game sends each guest only what the guest's screens show of an empire it has not met. The screens look the same as before, except for the four differences listed below.

- One filter does it, on the copy that is sent: `crates/core/src/view/guest.rs`. The host still answers forecasts and chooses a turn's news from the full view.
- Always sent: the seat, whether a person plays it, whether it is alive, and its VP with their sources. A mission says only whether its VP can be lost.
- Sent only while a screen can show them: its era, once a city, unit or tile of it is on the guest's map, because the map draws its towns in that era; its army points, once the War plate or a call to arms can compare them (a city or unit of it is on the map, it is the coalition strip's empire, or a war would bring it in); and its wars, while it is the empire the coalition strip is about or fights that one.
- Two empires can play the same people. The screens then add the seat's name to a met one ("Athens · AI 6") and give the later one another colour, even while the other is unmet. The host sends those two facts about the met empire, so names and colours are the same for every player and do not change on first contact.
- Queuing a War names the empire on every screen, so the host then sends its name, its people, its AI level, its marks on the map, its missions (the Missions page then offers its tree) and its row in the Rivals list, with its work on a Royal Tomb and, where the game has decadence, its lead above the average. The War can be cancelled, so it does not count as contact: whom it fights, its economy, its Power, its Great Works and its era off the map stay out, and cancelling hides it again.
- The turn's news says "an unknown empire". The event then names another unmet seat, also for the members of a team, so that it does not tie a seat to a fact. News of a place, such as a finished Great Work, keeps the true seat of an empire on the guest's map, whose city shows it. The fall of Constantinople and the cities settled after it name another unmet conqueror in the same way, and another fallen empire when two are gone. What taking Constantinople would bring is sent for an unmet Byzantium only with a War queued on it and its capital on the guest's map.
- A treaty offer says how many unknown empires it would bring a war with. Who founded or lost a city, whose mark or Great Work stands on its land, and whom its garrison waits for can also be "an unknown empire". Both then hold another unmet seat. The true seat stays in three places where a screen ties it to an empire: an offer that brings the same war as a call to arms you hold, a city of yours founded by an empire whose War plate you can open, and the original capital lost by an empire whose new capital you see. A War declaration also names the true seats of the empires it brings in, because the War plate shows their army points.
- The screens add up a team's army points, Gold, cities and Science, so one member's row carries the whole. A queued War names its target on the screens, but not in offers or as a city's founder, which still say "an unknown empire" or nothing.
- Another empire's price for an unmet empire's city is sent without what it is made of, which counts guards nobody can see.
- The seat list of a guest in a seat leaves out the peoples it has not met.

**What looks different, on purpose:**

- For every player, Diplomacy's line about a met empire's betrayal says "an unknown empire" when you have not met the betrayed one, as the turn's news does. Before, it named that empire. The guest is sent the record with another unmet empire in its place.
- In a game whose AIs play at different levels, a guest sees the levels once it knows of two different ones, not before.
- For every player, when the advisor says why it picks a military technology, it now compares your army with that of the whole team of a nearby unmet empire, not of that empire alone. Only a team of two or more unmet empires can give another reason than before.
- The notice after a guest queues a War on an unmet empire says "an unknown empire" until the host answers, then the name.

**Why:** Principle 2 of the AI empires charter holds the AI to what a player could see on screen. A guest who opens the browser's developer tools should learn no more than that either.

**Left out:** a solo player's browser and the host's browser run the whole game, so they hold everything. Before anyone has a seat, the seat list (`/api/status`) still names every person's people, because the Choose your seat screen shows them.

Issue: #4185.
