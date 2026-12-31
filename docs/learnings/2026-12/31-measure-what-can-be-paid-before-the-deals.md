# Measure what an empire can pay before the turn's deals, not after them

2026-12-31, #4506.

A payment each turn must not come from goods the payer received that same turn. The first version took the stock left at the end and subtracted what had come in. That fails once the goods are sold on in between: an empire with 4 Iron that got 10 and sold 10 still holds its own 4, but 4 less 10 is nothing, so it paid nothing. It also counted only goods from a Peace, so goods from a Trade could still be passed on.

`concessions::Dealt` notes each empire's free stock before any deal of the turn, and a payment takes at most that, and at most what is left. No later step has to report what it moved. When adding a step between the deals and `stockpile::collect`, nothing more is needed for payers. A step that hands out goods to store after the collection must list them in `Dealt::arriving`, or a payment can take the last room in a full store and the goods are lost.
