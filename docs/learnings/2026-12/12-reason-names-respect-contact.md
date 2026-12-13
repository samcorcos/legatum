# Diplomacy reasons must respect first contact

Alliance chains reach teams a seat has never met. `alliance_conflict` and `join_blocked` walk whole
Alliance sides, so a refusal shown to one seat (or to both proposer and recipient) can involve a
third team one of them has not met. Naming it by faction in that string leaks the unmet empire
past the Diplomacy panel's first-contact hiding. A reason that can name a team reached through an
Alliance chain (Alliance conflict, same-Alliance declaration, guaranteed peace, call to arms, upkeep
waiver) goes through `empire_label_seen(state, d, viewers, team)`, with every
team that will read the string listed as a viewer; the fallback is "an unknown empire".
