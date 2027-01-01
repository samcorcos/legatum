# The empire picker groups empires as Standard and Advanced (2027-01-01)

**Decision (Sam):** the "Choose your empire" screen shows the six starter empires under **Standard**, and the rest below them under **Advanced**. Hovering over Advanced explains it: these empires change a basic rule of the game and are recommended for experienced players.

- Standard: Athens, Aztecs, Germany, India, Sparta and Switzerland. Advanced: every other empire. The group is `FactionSheet.tier`, so a new empire gets one when its tier is set.
- The groups show in every seat's picker, with an account or without. Random stands above both.
- Without an account, the Advanced heading also holds the "Create a free account" button, and its empires keep their locks ([#4646](../2026-12/31-free-account-factions.md)).

**Why:** the picker only said which empires needed an account, and nothing once the player had one. A new player needs to know which empires are easier to start with.
