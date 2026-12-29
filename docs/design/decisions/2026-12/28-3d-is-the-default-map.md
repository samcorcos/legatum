# The 3D map is the default (2026-12-28)

**Decision (user).** "Make 3d the default going forward. Still toggleable back to 2d, but I want the default experience to be the
3d experience." A game in a desktop or tablet browser opens in 3D, a game continued from a save included.

**What stays 2D.** A player who has chosen 2D under Settings, Map view keeps it. A browser without WebGPU, a phone and the installed
apps show 2D, and a 3D map that can't start or stops gives way to it and says so.

**What it costs.** A player who has chosen nothing now downloads the 3D map when a game opens. The 2D map stays up and playable
until 3D is ready. The game does not measure a slow computer and switch it to 2D: that player chooses 2D in Settings.

**Unchanged.** The 2D map is still a permanent part of the game (`27-2d-map-stays-as-the-strategy-view.md`).

**Replaces** "2D stays the default" in `21-optional-3d-map.md`, `25-players-can-choose-the-3d-map.md` and
`27-2d-map-stays-as-the-strategy-view.md`. Issue #2353.
