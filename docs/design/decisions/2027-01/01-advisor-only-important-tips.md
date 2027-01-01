# The advisor can speak only for important tips

On 2027-01-01 Sam was playing with the advisor on and found that the only choice beside “keep everything” was “Turn off for this game”. He asked for something like a map app's quieter voice: “only tell me things when it's an important thing that I may have missed, but I don't need your advice on everything.” (#5279)

- The advisor's card offers “Only important tips” in place of “Turn off for this game”.
- He then stands smaller behind the turn panel. A click still asks him anything.
- He speaks when the player may have missed a problem or an opening: War declared on you, an enemy near an undefended city, a much stronger army close by, air strikes with no defence, enemy Walls with no Siege, a city losing Food, a city that isn't growing or takes 12 turns or more when a Granary or the like would clearly help and be ready sooner (never for Egypt, which builds with the Food it would grow on), a missing or dying material, unspent Gold, and a mission that can begin or waits for the player. The four big moments he steps forward for also stay, and so does his one introduction of the Empire view, which comes even with his tips off (`01-empire-view-opens-in-the-medieval-age.md`).
- Lessons, routine steps, and advice on builds, research, unit orders and diplomacy stop. So does anything This Turn already shows.
- “Show all tips” on his card brings the rest back.

Turning him off stays possible in Settings, for this game or, with a free account, for new games. Sam wanted some friction there: “He should always be there unless you really want to turn him off, which we don't need to specify how to do it.” So the card and the Guide don't mention it, and the command bar opens Settings instead of turning him off. Settings no longer invites a player without an account to sign in “to hide advice in new games”; the switch for new games appears there once the player is signed in.

The choice belongs to one game on one device, like the on and off switch (`01-advisor-per-game.md`).

Which tips count as important was the agents' choice. The list is `IMPORTANT_TIPS` in `app/src/ui/advisorTips.ts`.
