# An order that skips a rule must skip it in every screen that leads there

29 December 2026, review of #4127. An imposed Peace is allowed on the War's last turn and over an open offer. The core and the peace table knew that. The buttons and advisor tips that open the table still read the ordinary offer's `blocked_reason`, so the player could not reach a legal order. Tests that opened the table directly passed.

When an order bypasses a check, test it from the first screen to the queued order, on desktop and phone, in each state the check blocks. The app now has one place that says so (`limitedWars.ts::imposable`).

The AI had the same shape of mistake: its ranking put a winning Peace first, but a filter before the ranking had already dropped it. Check for the winning move before any cost that assumes the game goes on.
