# The world behind the setup screens is one picture (2027-01-01)

**Chosen by the agent, open to the maintainer's correction.** Part of step 3 of #4843.

**Problem.** The setup, lobby and join screens show a small painted world behind them. It is the same world every time, but each visit painted it live. Since the 2D map became plain, that backdrop was the only thing that still used about 2,000 lines of map-painting code.

**Decision.** The backdrop is now a saved picture of that same world, `app/src/assets/art/setup-backdrop.webp` (36 KB). The code that painted it is deleted. The git history keeps it.

**What changes for a player.** The same view shows as soon as its file has loaded, instead of fading in once the land is painted. The title screen fetches it in the background, so it is normally there when the setup screen opens.

**To change the backdrop,** replace the picture.
