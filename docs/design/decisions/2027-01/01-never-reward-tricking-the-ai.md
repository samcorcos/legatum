# Never add a rule that only tricks the AI

2027-01-01, the maintainer, talking about a Mongol mission to raze a city ([#5031](https://github.com/samcorcos/legatum/issues/5031)).

**His words.**

- "I'm thinking we want the reputation system that the AI play with to be as similar to like human emotions as possible."
- On a mission that lets you burn a capital at no cost in reputation: "that is incompatible with our game philosophy. Because we're basically just gaming the AI. This is not how a human would play. Like if they saw you burn down a capital. A human would see your reputation as somebody who goes around burning down capitals."
- "our philosophy of how the AI should behave, is that it should try to replicate how a human would play the game, and we shouldn't include things like rules or aspects of gameplay or AI behaviors that are effectively just manipulating the AI or gaming the AI in some way."
- "the rule is that the reputation system, AI behaviors, rules, all of those things are intended to mimic to the extent possible, how humans would interact in the same situation."
- "Let's make sure that our philosophy matches that so that we don't accidentally introduce bad rules like I almost just did right now."
- On razing: "It still feels very threatening, just not quite as threatening because now they're not stronger."

**Decided.** Principles of AI Empires gets a sixth principle, "It reacts the way a person would", and Principles of Diplomacy 5 points to it. He asked for the addition: "this should be in the philosophy somewhere. But if it's not, we should add something along the lines of what I just described".

**What razing costs today, unchanged.** Burning a rival's city counts as a conquest: 4 points before weighting, the same as keeping it at Peace. An original capital can't be razed. The game weighs the points using the team's last published Power and army strength and its city count at the end of the turn. Burning a city instead of keeping it can therefore cost fewer points, which fits what he said about it being slightly less threatening (`crates/core/src/limited_wars.rs::destroyed_points`, `position.rs`).
