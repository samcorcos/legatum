# An online guest's browser is not sent what its screens hide about unmet empires (2026-12-31)

**Decision:** The host of an online game sends each guest only what the guest's screens show of an empire it has not met. The screens look the same as before, except for the three differences listed below.

- One filter does it, on the copy that is sent: `crates/core/src/view/guest.rs`. The host still answers forecasts and chooses a turn's news from the full view.
- Always sent: the seat, whether a person plays it, whether it is alive, and its VP with their sources. A mission says only whether its VP can be lost.
- Sent only while a screen can show them: its era, once a city, unit or tile of it is on the guest's map, because the map draws its towns in that era; and its wars, while it is the empire the coalition strip is about or fights that one.
- Two empires can play the same people. The screens then give the later one another colour, even while the other is unmet. The host sends the colour of each met empire, so colours are the same for every player and do not change on first contact.
- Queuing a War names nobody ([31-queued-war-names-nobody.md](31-queued-war-names-nobody.md)). It shows the empire's own landmarks on the map, and on a city's seal and card its mission there and how long its Royal Tomb still takes. So the host sends those then, without the turns of a mission. The card gives the mission's name, which only one people has, so the host then sends the people too. It sends no other fact about the empire. Cancelling the War hides them again.
- Its army points are never sent, since no screen gives them. Between a coalition's first member and its launch, the strip adds up only the members the guest has met ([31-coalition-hides-unknown-armies.md](31-coalition-hides-unknown-armies.md)). So the host sends those members' figures, and for each other member only that it has joined. While the guest has not met the leader, it sends the whole army of each member the guest knows, and neither the total nor how much of it reaches the leader, which would tell how far away the leader is (#4682).
- The turn's news says "an unknown empire". The event then names another unmet seat, also for the members of a team, so that it does not tie a seat to a fact. News of a place, such as a finished Great Work, keeps the true seat of an empire on the guest's map, whose city shows it. The fall of Constantinople and the cities settled after it name another unmet conqueror in the same way, and another fallen empire when two are gone. What taking Constantinople would bring is not sent before the guest meets Byzantium.
- A treaty offer or a War declaration says how many unknown empires it would bring into a war. Who founded or lost a city, whose mark or Great Work stands on its land, and whom its garrison waits for can also be "an unknown empire". Both then hold another unmet seat. The true seat stays in four places where a screen ties it to an empire: a declaration that brings in an empire with something on the guest's map, whose units the battle preview then treats as hostile, an offer or declaration that brings the same war as a call to arms you hold, a city of yours founded by an empire whose War plate you can open, and the original capital lost by an empire whose new capital you see.
- Its conquest points are sent only as the coalition strip's own figure, once its neighbours may unite against it. The guest's own points are weighed against the empires the guest knows, and payments for peace are told to the two teams, so neither needs hiding ([31-payments-for-peace.md](31-payments-for-peace.md)).
- Barbarians take the strength cut of the hardest AI empire, met or not. A unit's cut is sent only where it takes off at least one point, which its card shows.
- Another empire's price for an unmet empire's city is sent without what it is made of, which counts guards nobody can see.
- The seat list of a guest in a seat leaves out the peoples it has not met.

**What looks different, on purpose:**

- For every player, Diplomacy's line about a met empire's betrayal says "an unknown empire" when you have not met the betrayed one, as the turn's news does. Before, it named that empire. The guest is sent the record with another unmet empire in its place.
- In a game whose AIs play at different levels, a guest sees the levels once it knows of two different ones, not before.
- For every player, the advisor no longer compares your army with that of an empire you have not met: neither in the tip to build up your army, which gave its army points, nor as a reason for a military technology. The War plate gives no army points for such an empire either.

**Why:** Principle 2 of the AI empires charter holds the AI to what a player could see on screen. A guest who opens the browser's developer tools should learn no more than that either.

**Left out:** a solo player's browser and the host's browser run the whole game, so they hold everything. Before anyone has a seat, the seat list (`/api/status`) still names every person's people, because the Choose your seat screen shows them.

Issue: #4185.
