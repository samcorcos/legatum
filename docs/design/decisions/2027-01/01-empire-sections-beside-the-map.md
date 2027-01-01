# The sections of the Empire view also stand beside the map

2027-01-01, [#5068](https://github.com/samcorcos/legatum/issues/5068), part of [#4798](https://github.com/samcorcos/legatum/issues/4798). Behind `?empirezoom=1`, off by default. Sam asked for the Empire view to replace the Cities, Army, Diplomacy and World market windows. A player needs those before the Medieval Age opens the view, and on the 2D map, which has no Empire view. So the same side panel also opens beside those maps.

**This is the agents' choice, not Sam's, and he can change it: on the 3D map, from the Medieval Age, a click or a key that asks for a section zooms out to the Empire view.** The other choice was to open the panel beside the close map there too. Zooming out keeps one place for each section once the view is open, and Tactical goes back to where the player was. To change it, take the zoom out of `openPanel` in `app/src/map/empirePanelShown.ts`. A click on a material zooms out too. If playtests find that jarring, only a material's Buy and Sell would open beside the close map, and Cities, Army, Diplomacy and the portraits would keep zooming.

| Map | Before the Medieval Age | From the Medieval Age |
| --- | --- | --- |
| 3D | Beside the close map: Cities and Army, or Diplomacy and Trade | The Empire view, at the section asked for |
| 2D | Beside the map: the same two pairs | Beside the map: all five sections |

- **There is one panel, never two.** It is the same part of the page in both places. Changing between 3D and 2D keeps the section, the material, the rival and an order half written. When the Empire view comes in under an open panel, it takes the panel over.
- **Only the player's click or key opens it.** When the game moves the camera by itself, the panel neither opens nor closes.
- **It makes room for the map.** Escape or × closes it. So does choosing a unit, Show on map, and picking a tile or a mission's city. C opens Cities, and closes it again. Choosing a city keeps it open, because the city's own panel stands on the other side. While it is open, the small map, the race and the missions are hidden.
- **Return goes to the next decision.** With none left, the first Return closes the panel, and only the next one ends the turn. A button in the panel keeps Return only for a player who moves with Tab. A keyboard player who closes the panel is back on the button that opened it.
- **Someone who watches one empire has all five sections in every Age**, without orders. God view keeps the race and the Overview as they are.
- **Relations** in the command bar opens the table of wars and Alliances at the foot of Diplomacy, in place of its window. Buy materials and Sell materials open Trade, and a material chosen there opens on that side.
- **The advisor only points at sections that are there.** With Cities and Army open, a lesson about Diplomacy, Trade, the race or the missions waits until the panel closes. While the panel is closed, the lesson on comparing prices leads through Diplomacy to Trade and a material.
- **With `?desk=1`** the rail and the panel stand in the same place, so opening one closes the other.
- **Buying a material that is also sold every turn** shows the standing sale and a link to change it. With both rules on one material, every screen names the amount really kept, the higher of the two, as the engine does.

**What is left before the switch goes on for everyone** (the next pull request on #5068):

- **The trading screen's additions** (#4768, `claude/trading-screen`) go into the Trade section before the World market window is removed: the market's news with its advisor lesson, and the three figures for each material with price arrows. The rule that keeps a stock by buying is there already.
- **The advisor's card must stay off the wide tables** (#5111). With a unit selected and All columns open, it covers the city and unit names at 1000x600 and 1280x720.
- **The introduction on a touch screen.** It covers part of a tapped tile's card, and at 1000x600 the edge of the Missions card. The tile's card hides while it is open, and it ends short of that edge.
- **A second C goes back.** After C or the Cities button has zoomed out to the Empire view, pressing it again returns to the close map. Today it opens the Overview.
- **The 2D map says when two sections become five.** One card when the Medieval Age begins there.
- **Below 960 pixels wide**, choosing a city closes the panel, because almost no map is left between the two.
- **More unit types on the screen at once** in Army (#5128).
- **The advisor, the Guide, How to Play and "Whole map"** still describe the old windows.
