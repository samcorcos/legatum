# The desktop app has the 3D map (2026-12-31)

**Decision.** The desktop app opens in the 3D map, as the website does, with the same Map view and Graphics quality settings. The
renderer and all its models are packed in the app, so 3D needs no connection. When 3D can't start or stops, the app shows 2D and says so.
On Linux that includes X11 desktops for now, and probably the Steam Deck's gaming mode (#4876).
*Updated 2027-01-01:* X11 desktops now start in 3D where Vulkan works, and in 2D where it doesn't (#4876). The Steam Deck is still to be checked.

**Why.** The maintainer decided on 2026-12-31 that the 2D map becomes plain and fast, with far less detail. The app would then have had
no detailed view. Issue #4844, part of #4798.

**Why the app was 2D until now.** 3D was unfinished and off by default everywhere when the choice was added (#2964), and the app builds
left it out so that an unfinished map could not reach players. 3D has been the website's default since 2026-12-28, so that reason is gone.

**Replaces** "the installed apps show 2D" in `28-3d-is-the-default-map.md` and "the installed apps stay 2D" in
`25-players-can-choose-the-3d-map.md`. The 2D canvas in `31-retire-painted-browser-map.md` still draws the app's map when 3D can't.
