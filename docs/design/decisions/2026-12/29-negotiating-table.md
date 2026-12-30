# One negotiating table for every deal on desktop (2026-12-29)

Sam rejected the old desktop peace table: "this view feels more like a prototype than a final product". Issue #4141 replaces every desktop negotiation screen with one table: trades, Open Borders, Alliances, offers you receive, counter-offers, ending a war, asking for a city and Impose Peace. A call to arms and a War declaration use the same frame. The phone keeps its own pages.

**Decided.**

- **The two leaders and what they can trade are the screen.** Each leader's painting stands at its side with both faces whole, and the empire's name and a few figures right under it: Gold and income in a trade; weariness, army points and conquests in a war.
- **The deal is two lists, You give and You get.** One row per term: its picture, its name, a short status, the amount and a × at the right. Treaties and Peace are rows too.
- **What is available stands under each list, in the same rows, with a +.** One click moves a row into the deal and one click moves it back. A row is in one place at a time. Goods an empire can't trade are greyed, with the reason.
- **Their answer is one line, with the fix as the main button.** When the other empire refuses, the main button makes a change it would accept ("Drop Pylos", "Drop Open Borders", "What would it take?"). The game's own answer check finds the change. The offer itself stays beside it, still named by what it does ("Demand Germany's surrender", "Send demands", "Offer Peace"). When no change would work, no button is filled.
- **What the table shows is what is agreed.** The rows and the order come from the same terms. An offer of theirs is drawn from the offer, not from the cities you may ask for, so a free city of yours that they demand is always listed before Accept. You can't offer such a city yourself, so a counter-offer leaves it with you. A War that accepting an Alliance starts is named beside Accept.
- **One guard against accidents at every table.** It stops an ordinary double click, a held key or a stutter of the page from sending or answering terms that changed under it, and from ending the turn behind a table that has just closed. The buttons under the table, and the keys A and D, act only on a press begun at least a quarter of a second after the player could first see those buttons as they are. The later clicks of a double click and the repeats of a held key belong to the press that began them. The buttons are faint while they wait. Once the table has closed, a new press works at once anywhere, such as on Undo; only ending the turn still waits the quarter of a second, because it can't be taken back. It isn't meant to stop every sequence someone could contrive: offers and answers can be cancelled until the turn ends. New buttons need no guard of their own (`app/src/negotiation/guard.ts`).
- **Their offer is open to accept only while every term is theirs.** The heading, the rows and the buttons all follow that one comparison. Undoing the last change brings the whole offer back, Gold included.
- **The treasury shown is the one that pays.** On a team, that is whoever made the offer. Until someone accepts your offer nobody knows who pays, so every member's Gold is listed and none is projected.
- **An ordinary Peace is always sent with "Offer Peace"**, as a counter-offer too. The heading and the note under it say it answers their offer.
- **Three quick treaties at most** start the end of a war.

**Rejected by Sam on 2026-12-29. Don't propose these again.**

- **The live map on the table.** He saw it in the running game: "drop the map. it looks cool but it takes up too much space. the focus should be on the two factions and it should focus on the trades and stuff that are available."
- **Cards or tiles for the terms:** "this is weird... it should be a list with icons/images. not cards like this".
- A plain text form with small icons (the screen this replaces), and For and Against bars.

**Paintings worth adding later.** Gold and Gold a turn share one painting, told apart by a "/ turn" mark. Open Borders, Alliance and Peace use their engraved emblems beside painted goods.
