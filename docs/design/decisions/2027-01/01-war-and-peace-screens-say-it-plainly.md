# War and peace screens say plainly what happens

2027-01-01, the user, playing ([#5029](https://github.com/samcorcos/legatum/issues/5029)).

**The user's words.**

- On the forecast for a city with a unit inside: "it doesn't neatly show me which one I'm doing damage to and how much... they're effectively combined so... we can have two bars that show how much damage I'm going to do to which one but we need some clearer way to make it clear what I'm attacking."
- "the place to cancel a war declaration by the way is extremely non obvious."
- "since I captured Egypt's last City, at this point what I would expect to happen is there's something that comes up that says negotiate, impose peace with them."
- On an offer asking for payment: "this UI is honestly extremely confusing. It says your cities comes home, does that mean he returns it to me?... then it says I pay gold at once, you have 700, you pay $500... is he basically saying they want me to pay them 500 gold and 20 niter to get my city back?"

**Decided.**

- The forecast shows a bar for the city and another for its garrison, each with its name and its loss. The one the attack doesn't hurt says "no damage". When Air Defence stops a strike but your other attacks land, both bars show what the others do.
- A War declared this turn stays in This Turn with a Cancel War button until the turn ends. Their cities have the same button, and so does the coalition card for the rival it names. In the Empire view the button stands in the Overview, where This Turn is. Only one of them shows at a time. Cancelling also drops the attacks and moves that only the War allowed, and Undo brings them back. Every other way to cancel it does the same.
- On the turn a rival's last free city falls, This Turn offers Impose Peace. It is a card, not a dialog. The player can ignore it, and it does not come back the next turn. Opening the saved game again on that turn still shows it. Diplomacy still has the button. The Empire view's Overview shows the same card.
- An offer that settles cities starts with one sentence, what it costs and what it brings: "You pay 521 Gold and 20 Niter to get Memphis back." A payment is always in it, with who pays. The list below says what happens to each city. There a city "returns to you"; it no longer "comes home".

**Known gaps, online only.** This Turn doesn't offer Impose Peace in these two cases. Diplomacy still has it.

- A guest whose page was closed while the turn resolved.
- A host who opens an online game again from a saved file.

Two more, on a bad connection, are left for later work:

- When a War is cancelled and the host doesn't answer, Ready asks the player to press it again after 5 seconds. However often that happens, it doesn't offer to reconnect.
- The host's answer doesn't say which list of orders it is about. If the connection drops and an answer is lost with it, an order that needed the cancelled War can stay in the list, shown as refused.

The rules are unchanged.
