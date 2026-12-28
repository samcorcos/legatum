# A savings goal must show the total to reach

2026-12-28, #3520.

- **What happened:** a mission asked for "150 more Gold than when the mission began" and counted "0/150". The maintainer had more than 150 Gold and could not tell what to reach.
- **Cause:** the screen showed the engine's own measure (Gold saved since the start), which the player cannot see anywhere else. The treasury is the number on screen.
- **Fix:** the card counts the treasury against the total ("160 of 310 Gold"). The app works it out as `gold - (saved ?? have) + need`, from fields the view already sent. Gifts, deals and prizes raise the total. A rival's total stays hidden, because it would give away its treasury.
- **Same flaw elsewhere (#3680):** growth counted citizens gained since the start, and a great deed under way (tomb turns, veterans retired) showed no count at all. The engine now sends both as `DeedProgress::total`.
