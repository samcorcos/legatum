# The Empire view opens in the Medieval Age

2027-01-01, [#4798](https://github.com/samcorcos/legatum/issues/4798), step 6. Behind `?empirezoom=1`, off by default. Sam asked for a game that can "gracefully transition over the course of a game from tactical stuff into grand strategy", with this view as "the entry point to start nudging people towards that". The Age, and that it opens for everyone at once, were decided in `docs/design/decisions/2026-12/31-zoom-out-to-the-empire-view.md`. How it opens is Claude's choice.

- **It opens for everyone in the same turn**, when the World Age reaches the Medieval. The World Age is the newest Age any empire has entered, and it opens missions the same way. An empire's own research does not matter, so nobody in an online game is ahead.
- **One rule decides** (`app/src/empireUnlock.ts`). The wheel, a pinch, the keys, the two buttons, the command bar and the turn report all ask it. Until then the map, "Whole map" and the old windows work as they do without the view.
- **The Empire button is there from the start, locked.** It is greyed with a lock, and the pointer, the keyboard or a tap shows "Opens when the Medieval Age begins, for everyone." It unlocks in the same place, with a ring round it until the player has been shown the view.
- **Opening never moves the map.** A player who is zoomed out when it opens stays on the 3D map until they zoom or press the button.
- **The advisor introduces it, even with his tips off.** He steps forward as he does for the four big moments (`ui/ask/moments.ts`). Discovery lessons were the other choice: they run only with tips on, and they are small cards limited to one a turn. A big moment is large, can be dismissed, and blocks nothing. He says what the view is, how to get there and how to come back, and one button goes there. With tips off he then leaves again.
- **Once in each game for each player.** Closing it, going to the Empire view, or five seconds on the screen counts as seen. If the turn ends sooner, it comes back on the next one. A game saved after the Medieval Age that never showed it shows it after loading. Going back a turn locks the view again, and the introduction is not repeated.
- **It waits** for an offer, a call to arms, a city under attack, an order that needs fixing, and a more urgent big moment.
- **Someone who only watches, an eliminated player included, always has the view** and is never introduced to it.
- **The 2D map has no Empire view**, so it has no button and no introduction. A player who changes to 3D later gets both then.
