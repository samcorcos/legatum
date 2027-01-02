# What the first four-hourly browser run found (2027-01-02)

Five tests broke in the 34 merges since the last full run. Two were faults in the game. Refs #5325, #5326, #5327, #5256.

- **A panel that slides out is still on the screen.** Since #5292, asking the command bar for Orders within about 0.2 seconds of a city closing the side panel opened This Turn inside that panel, and it went away with it. `shown` stays true until the panel has gone; only `beside` or the Empire view says that it stays. Leave out controls inside a panel that is closing. Code that waits for a control must also stop when the control will never come: the desktop frame's This Turn leaves out an empty list of orders, and a search that goes on can take the focus from the player later.
- **The advisor's longest answer didn't fit 1000x600.** The seed's map had changed, so he had one more sentence to say, and the last line was cut off. A test on one seed shows only the answer that seed gives.
- **A fixed point on the top bar is not a safe place for the mouse.** #5291 kept the word Cities on its button, which moved the date under it and opened its tooltip. Look for a bare stretch instead.
- **Press Enter in the command bar only once a row is highlighted.** Until the Guide has loaded, Enter deliberately does nothing for a word only the Guide explains.
- **`why_red.py` named the right change first for Orders (#5292) and missed #5291,** which shares no words with the India tests. Which merge changed that seed's map was not traced.
