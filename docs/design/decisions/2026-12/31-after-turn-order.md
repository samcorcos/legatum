# 2026-12-31: The order of screens and sounds after a turn (#4450, #4451)

**Decision.** After a turn resolves, the player sees and hears it in this order:

1. The fights of the player's team, one at a time.
2. First contact with an empire that one of this turn's alarms names.
3. The full-screen alarms.
4. The story cards, first contact with any other empire included.
5. The promotion window.

Four rules go with it:

- **A War you declared yourself raises no alarm.** You confirmed it when you gave the order, so the turn report's line is enough. If other empires join against you because of it, one alarm names them all. A War declared by your teammate or through your coalition still raises its alarm, because you did not give that order. So does a War that both sides declared on the same turn.
- **First contact at War is not a welcome.** The leader speaks a hostile line instead of the usual greeting. Most lines are the ones the leaders already used to answer a declaration of War. Rome, Athens, Byzantium, the Mongols, Germany and India have new ones, because theirs were only true when you had declared.
- **The promotion window waits, but can always be reached.** A Promote button or This Turn opens it while story cards still play. For 0.6 s after it replaces another screen it takes no perk and no key, so a press meant for that screen can't choose a perk.
- **A big sound plays as its own alarm or card opens, once.** This holds after Skip, with map animations off and with reduced motion. A sound with no alarm or card (a fight won or lost, a warning) stays at the start of the turn.

This keeps the rule from `21-fights-before-alarms.md`: every alarm waits for the fights, and none is lost.

**Why.** In the recorded turns behind #4450 and #4451, the promotion window covered a captured city, an empire introduced itself with "Welcome" after its own declaration of War, and the player was told in full screen about a War they had just declared. The sound of a lost city played before the fight that lost it, which gave the result away.
