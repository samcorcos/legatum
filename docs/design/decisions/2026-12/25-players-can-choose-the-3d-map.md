# Players can choose the 3D map in Settings (2026-12-25)

**Decision (user, by merging the pull request that adds this file).** The live site holds the 3D tabletop map. 2D stays the default:
3D starts only after the player chooses it under Settings, Map view, and the browser downloads nothing of it before that. Phones and
the installed apps stay 2D.

**Why.** It meets what `21-optional-3d-map.md` asks for before release: the same game in both views, a way back to 2D when 3D fails, and
no cost for a player who never asks for it.

**Speed.** On the target Mac (M3 Max, 2880x1800, full detail) the frame times meet the 60 fps target in all 35 one-minute trials of
2026-12-26: 18 on an earlier build, 17 on this one. Seven of the 35 miss the check on work waiting for the graphics chip, and the cause
is not known. The Mac's screen was locked during both runs, so the figures are provisional until they are compared with it unlocked.
Figures and limits: issue #2820.

**Turning it off.** `LEGATUM_WEB_MAP: 0` in `.github/workflows/deploy-web.yml`. After the next deploy the newest version has no 3D
setting, and a player who had chosen 3D gets the 2D map there. A tab left open keeps 3D until it reloads, and so do the earlier builds
the site still serves for old saves (up to 30 days). The browser keeps the choice, so 3D comes back if the site gets it again.
