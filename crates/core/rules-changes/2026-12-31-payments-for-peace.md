# Payments for cities handed back, and conquests weighed by position

A Peace that hands occupied cities back can also name one payer and one recipient on opposite sides
(#4506, `concessions`): Gold at once, one strategic resource at once or each turn for 30 turns, or
both. `Order::ProposeSettlement` and `Settlement` gain `concession`, left out when there is none.
`DiplomacyState::concessions` keeps what was promised and what arrived. What is due each turn comes
before works, new builds, purchases, upgrades and deals. New events: `ConcessionDelivered` (the first
payment, a short one, the first full one after it and the last), `ConcessionCancelled` and
`ConquestsCounted`.

Conquest points are kept in hundredths: a city brings 400, an original capital or a city never taken
800, a payment 100 or 200, and the line is 1,200. All that a team gains in one turn is weighed once by
its Power, army and city count beside the average team it knows, from 25% to 150%, and stored as one
`Conquest` with its weight. A save from before counts its old points on the old scale, so it is
refused like any other rules change.
