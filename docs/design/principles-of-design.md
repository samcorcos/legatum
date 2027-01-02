# Principles of Design

These are the enduring principles behind how Legatum looks and how it presents information: its map, art, screens, and text. They do not cover game rules, which start in the [design doc](design-doc.md). When the game contradicts a principle, fix the game. Living details belong in the [art skill](../../.claude/skills/legatum-art/SKILL.md) and the [UI skill](../../.claude/skills/legatum-ui/SKILL.md). Only the maintainer changes this file.

**Players should be able to see what is happening, understand why, and know what to do next. Art should make the game beautiful without making it harder to read.**

1. **The map must be readable at normal play zoom.**
   Players can tell borders, terrain, cities, and units apart directly on the map, without opening a panel.
   - *Teaches:* look at the map first to understand your position.
   - *Settles:* when decoration makes something important harder to see, reduce the decoration. Do not fix an unreadable map by adding a panel that explains it.

2. **Cities and territory visibly show growth and war damage.**
   A large city looks larger than a small one, developed land looks developed, and damaged places look damaged.
   - *Teaches:* you can see what you have built, and what a war has cost.
   - *Settles:* the map shows these changes by itself. Never require players to place buildings or districts by hand to make a city look right.

3. **Art looks painted and historical, not cartoonish or photorealistic.**
   Units look like painted miniatures with distinct silhouettes. Places and clothing come from real history, and the tone is serious.
   - *Teaches:* recognise a unit by its shape and its owner by its colour.
   - *Settles:* choose a clear shape over realistic detail. Reject art that is hard to identify during play.

4. **Ambient animation must be subtle and must not mislead.**
   Small movements, such as waves on a beach, make the world feel alive.
   - *Teaches:* when something on the map demands attention, it matters.
   - *Settles:* remove any ambient animation that distracts from units, looks like an alert, reveals something hidden by fog, or slows the game.

5. **Every number shows its breakdown, and every choice shows its forecast.**
   Players can see what makes up a number and what an order is expected to do before they commit to it.
   - *Teaches:* compare the results of your options, then choose.
   - *Settles:* players should never need a plugin, a spreadsheet, or a website to understand a number. If the game cannot explain a number clearly, simplify the rule behind it. Default to no hidden variables: show the rules, and whether an AI will accept the terms on the table, so players do not waste time guessing. What a human rival would keep to themselves may stay hidden, such as a plan to declare War. A forecast says what is unknown and never reveals hidden information.

6. **The next action is always obvious, and screens stay uncluttered.**
   Each screen has one clear main action. Anything clickable looks clickable before the pointer reaches it.
   - *Teaches:* you can always find how to continue.
   - *Settles:* do not give several buttons equal emphasis. Move rarely used controls into a menu or search instead of showing them all the time. When an expected action is unavailable, say why.

7. **Rules text is short and plain. Details live in the Guide.**
   Cards and tooltips state the rule in everyday words.
   - *Teaches:* learn the basic rule while playing, and look up the details when you need them.
   - *Settles:* move exceptions and edge cases to the Guide. If a rule cannot be stated in one plain sentence, simplify the rule. Lore may be colourful, but rules text may not.

8. **The 3D map is a real place, not a board game.**
   Things keep their size, move under their own power, face what they are fighting, and never appear, vanish or change shape without a visible cause.
   - *Settles:* cities and units deliberately use different rough scales, so that the game is easier to understand.

## The screen test

*Can a player look at this screen and say what is happening and what they can do next?*

Ask it of every map view, panel, and card. If the answer is "no", make the screen clearer before adding anything to it.

## When principles collide

- **Beautiful art vs. a readable map (1 & 3):** readability wins. Change the art until it is both.
- **Full information vs. uncluttered screens (5 & 6):** show the result that affects the decision, and open the full breakdown on request. Never remove the breakdown to save space.
- **Short text vs. complete information (5 & 7):** a short rule must still be true. If an exception affects the choice the player is making now, show it in the forecast.
