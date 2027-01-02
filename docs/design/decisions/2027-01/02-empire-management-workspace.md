# Full-screen Empire Management workspace

2027-01-02, [#5377](https://github.com/samcorcos/legatum/issues/5377). Replaces the 352 px five-tab sidebar layout in [01-empire-sections-beside-the-map.md](01-empire-sections-beside-the-map.md) and the side-panel placement line in [02-market-board-and-trade-beside-the-map.md](02-market-board-and-trade-beside-the-map.md).

**Decided by the maintainer (Option A):** cramming Overview, Cities, Army, Trade and Diplomacy behind a five-tab strip in a 352 px right sidebar made players miss the tabs and forced narrow tables, "All columns" toggles, and hiding the market list whenever one material was opened. Empire management belongs in one dedicated full-screen workspace, while the Industrial Age Empire zoom view ([#5368](https://github.com/samcorcos/legatum/issues/5368)) stays focused on the strategic 3D map.

## Layout and behaviour (PR 1)

- **One panel, two layouts.** `.empire-panel`, `useEmpirePanel`, `openPanel` and `.ep-nav` / `data-section` stay the single implementation. On the zoomed-out Empire map it sits as the 352 px Overview column (`panelWidth()` stays `352` so the map fit and approved zoom motion never break), with clear section buttons to Cities, Army, Trade and Diplomacy above Overview instead of cramped tabs. Opening any section widens the same element (`data-workspace="true"`, `data-dismissible="panel"`) into the full-screen workspace without creating a modal `<dialog>` or a second store.
- **Top bar, online timer and turn button stay visible and usable.** The workspace sits under the top bar (`--hud-height`) and above the turn dock (or `.d-console` in `?desk=1`). It never covers alarms, story cards, or connection banners.
- **Opening a section never moves the camera.** `openPanel` no longer calls `goTo(true)` and `cameOut` is deleted. Only zooming, `M`, or the Tactical and Empire buttons change the map view. Closing returns to the exact same view, place and zoom.
- **All five sections from turn 1.** Overview, Cities, Army, Trade and Diplomacy are available from turn 1 on both 3D and 2D maps (`pairOf` and the 2D advisor notice are deleted). God view keeps its three whole-world sections (Overview, Trade, Diplomacy). The Industrial Age unlocks only the zoomed-out 3D Empire map.
- **City panel beside the workspace (`>= 960 px`).** Opening a city from the Cities list opens `.city-panel` on the left and starts the workspace to its right (`--dock-end`), so the player can step through cities without leaving the list or moving the camera. Below 960 px choosing a city closes the workspace.
- **Every column by default.** Cities and Army always show all columns, and Diplomacy's Relations table shows full empire names; the `wide` setting, "All columns" and "Show names" toggles are deleted. Overview, Trade and Diplomacy sit in a centred column of readable width in PR 1 (two-column Trade and Diplomacy follow in PRs 2 and 3).
- **Ending the turn closes the workspace**, as do choosing a unit, Show on map, and picking a tile or mission city, so fights, alarms and story cards are never hidden.
- **Advisor placement.** While the full-screen workspace is open, `advisorStage.ts::readScreen` yields the standing figure and `Advisor.tsx` docks into its compact `.in-dialog` bar along the foot of the workspace, ringing visible controls inside or above the workspace and hiding rings for covered map tiles. On the Empire zoom map's 352 px Overview column, the advisor still stands beside the map as before.

## Agent choices (reversible)

- **No side ticker for Trade.** Trade lives in one home (the full-screen workspace) rather than duplicating a narrow side ticker beside the map.
- **The Empire map keeps the 352 px Overview column** with clear launch buttons to Cities, Army, Trade and Diplomacy above it, keeping Victory race, This Turn, alerts, missions and the approved zoom-out fit intact.
