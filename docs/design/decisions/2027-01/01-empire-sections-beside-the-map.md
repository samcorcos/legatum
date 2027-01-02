# The sections of the Empire view also stand beside the map

2027-01-01, [#5068](https://github.com/samcorcos/legatum/issues/5068), part of [#4798](https://github.com/samcorcos/legatum/issues/4798). On for everyone since 2027-01-01 (#5068). *(Updated 2027-01-02 by [02-empire-management-workspace.md](02-empire-management-workspace.md), [#5377](https://github.com/samcorcos/legatum/issues/5377): all five sections now open in one full-screen workspace from turn 1 without moving the camera on both 3D and 2D maps, deleting the pre-unlock pairs and zoom-out in `openPanel`, while the Industrial Age 3D Empire map keeps the 352 px Overview column with clear buttons to Cities, Army, Trade and Diplomacy above it.)*

Sam asked for the Empire view to replace the Cities, Army, Diplomacy and World market windows. A player needs those before the Empire map opens, and on the 2D map, which has no Empire view. So the same panel opens on those maps too.

**This is the agents' choice, not Sam's, and he can change it: on the 3D map, from the Medieval Age, a click or a key that asks for a section zooms out to the Empire view.** *(Updated 2027-01-02 by [02-market-board-and-trade-beside-the-map.md](02-market-board-and-trade-beside-the-map.md), [#5361](https://github.com/samcorcos/legatum/issues/5361): Trade and top-bar material Buy/Sell links now open beside the close 3D map without zooming out, while Cities, Army, Overview and Diplomacy still zoom out when opened from outside the panel.)* The other choice was to open the panel beside the close map there too. Zooming out keeps one place for each section once the view is open, and Tactical goes back to where the player was. To change it, take the zoom out of `openPanel` in `app/src/map/empirePanelShown.ts`.

| Map | Before the Medieval Age | From the Medieval Age |
| --- | --- | --- |
| 3D | Beside the close map: Cities and Army, or Diplomacy and Trade | The Empire view, at the section asked for (Trade opens beside the close map unless already in the Empire view) |
| 2D | Beside the map: the same two pairs | Beside the map: all five sections |

- **There is one panel, never two.** It is the same part of the page in both places. Changing between 3D and 2D keeps the section, the material, the rival and an order half written. When the Empire view comes in under an open panel, it takes the panel over.
- **Only the player's click or key opens it.** When the game moves the camera by itself, the panel neither opens nor closes.
- **It makes room for the map.** Escape or × closes it. So does choosing a unit, Show on map, and picking a tile or a mission's city. C opens Cities, and a second C undoes the first: it closes the panel, or goes back to the close map if C or the Cities button zoomed out from there. Choosing a city keeps it open, because the city's own panel stands on the other side. Below 960 pixels wide choosing a city closes it, because almost no map is left between the two. While it is open, the small map, the race and the missions are hidden.
- **Return goes to the next decision.** With none left, the first Return closes the panel, and only the next one ends the turn. A button in the panel keeps Return only for a player who moves with Tab. A keyboard player who closes the panel is back on the button that opened it.
- **Someone who watches one empire has all five sections in every Age**, without orders. God view has three of them (below).
- **Wars and Alliances** in the command bar (once called Relations, which still finds it) opens the table of wars and Alliances at the foot of Diplomacy, in place of its window. Buy materials and Sell materials open Trade, and a material chosen there opens on that side.
- **The advisor only points at sections that are there.** With Cities and Army open, a lesson about Diplomacy, Trade, the race or the missions waits until the panel closes. While the panel is closed, the lesson on comparing prices leads through Diplomacy to Trade and a material.
- **The 2D map says once when two sections become five.** The advisor tells the player when the Medieval Age begins there, in the place where he introduces the Empire view on the 3D map. Someone who changes to the 3D map later still gets that introduction. No everyday tip follows either introduction in the same turn; only what can't wait does, such as a city under attack or a call to arms. His tips start again the next turn. While he talks, the card of a tapped tile is hidden, and he ends short of the missions.
- **The advisor's card stays off the panel** at every width (#5111).
- **With `?desk=1`** the rail and the panel stand in the same place, so opening one closes the other.
- **Buying a material that is also sold every turn** shows the standing sale and a link to change it. Once an order is given, both rules for every turn stand below it, so setting one needs no form. With both rules on one material, every screen names the amount really kept, the higher of the two, as the engine does.

## God view shows only what is true of every empire

God view is the first empire's view with the whole map revealed. So the old windows, and the panel before this change, would call that empire's cities, units, stock and relations "yours". In practice nobody could open the old windows there: the Cities button is hidden, and the command bar, C and the links in the race are closed to everyone who only watches. So **this adds something and takes nothing away**. One empire's own sections are there when it is chosen under Spectating. The agents decided this, not Sam.

| Old window | In God view now |
| --- | --- |
| Victory race | Overview |
| Diplomacy: Empires | Diplomacy: every living empire, with VP and AI level. Its page has its Wars and Alliances, since when, and Show on map |
| Diplomacy: Relations | The same table, open under that list, with every empire named |
| World market | Trade: the price of every material |
| Cities, Army, Quick deals | Not there. Choose an empire under Spectating |

- C opens the cities of the empire you watch. In God view it says “Pick an empire to see its cities.”
- Going from one empire's cities or army to God view opens the Overview.
- Beside the 2D map, God view has no button for the panel. It is there after opening it through one empire's eyes. On the 3D map the Empire view shows it.
- A way to pick an empire inside Cities and Army was considered and left out: Spectating already does it.
- The market's news names every trader in God view (`view.rs::observer_view_for`), as the map there already shows every empire. A player still reads only the names of empires they have met. One empire's eyes see what that empire may. Saves and replays are unchanged.
- What each empire has free to sell is left out, because the view only knows what the first empire may see.

## The market's news is in Trade

The agent's choices, for everything the World market window shows to have a place before that window goes:

- **News is a link beside next turn's Gold.** It opens the window's own list in place of the materials. Opening it is what the advisor's lesson on prices waits for, and that lesson leads there, with the panel open or closed.
- **A material's page ends with its latest trades:** the last three turns it was traded in.
- **An empire that pays more than the market says by how much in the list too** ("Rome pays 68 Gold for 10, 4 Gold more than the market"), in the words of the material's page: the Price column is what buying costs, which is always more than selling pays. Until the market's own price is known, which an online guest can wait for, the list names nobody. The list names only buyers; one who sells below the market stands on the page.
- **Each empire on a material's page shows War, Peace or Alliance, and a price in Gold a turn says its total** ("Asks 5 Gold a turn, 150 Gold over 30 turns"), as in Quick deals, so the two ways to pay can be compared.
- **Somebody who only watches** reads the same news with every empire called by its name, or "An empire not met yet".
- **A refused rule is marked like a refused order**, in red, in this list and in the window's: "Can’t keep at least 100". Its reason and its Cancel are under "Trades this turn", as for any other refused order. The rule that stays in force is still named. The window used to name only one rule of two.

## The Whole map button goes once Empire does the same

The agents' choice, not Sam's.

- **On the 3D map, from the Medieval Age, there is no Whole map button.** Empire shows the same land, so two buttons side by side would do one thing. One that led back from a whole map opened before that Age stays until it is used.
- **Before that Age, and always on the 2D map, it stays, with its name.** There it is the only way to see everything.
- **M works everywhere.** On the 3D map from the Medieval Age it changes between Tactical and Empire, and the button that leads to the other view says so on hover.

## Left out on purpose

Where each part of the old windows went is in the pull request that turns the switch on. The agents left these out, besides the list in the issue:

- **The Gold you have**, above the deals: the top bar shows it. The old line also took off Gold already promised in this turn's offers and gifts. The top bar does not.
- **Food before the people eat** ("12 grown") in the list of cities: the city's own panel has both figures.

An empire's AI level, its refused offers and its betrayals moved from the list of empires to its own page. God view's list keeps the AI level.

**The old windows are deleted** (2027-01-01, the last part of #5068), and so is the `?empirezoom` switch. The sections are the only way to all your cities, your army, trade and diplomacy. Code they share with the negotiating table stays, such as `ui/diplomacyParts.tsx` and `ui/WorldMarket.tsx` (the market's form, standing rules and news).
