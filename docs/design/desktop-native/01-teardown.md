# Desktop teardown: what the current UI costs

Measured on the live build (playlegatum.com, 2026-12-15) with two saved games from the e2e fixtures: a turn-203 game (Switzerland, 8 cities, at War) and a turn-20 game. "Clear map" is the share of the window where a click reaches the map, sampled on a grid with `elementFromPoint`.

## Numbers

| | 1000×600 | 1440×900 |
| --- | --- | --- |
| Clear map, nothing selected (turn 203) | 56% | 74% |
| Clear map, unit selected (turn 203) | 28% | 56% |
| Clear map, city selected (turn 203) | 28% | 55% |
| Clear map, nothing / unit / city (turn 20) | 67% / 53% / 39% | 81% / 71% / 59% |

At the size the game is played at most (1000×600), selecting a unit in a late game leaves about a quarter of the window as map. The phone redesign's floors are 70 / 65 / 50; the desktop is below the phone on every one.

| Code | |
| --- | --- |
| CSS lines | 18,312 (`styles.css` 4,512; `FactionPicker.css` 879; `DiplomacyPanel.css` 837) |
| Breakpoints | 30 × `max-height: 700px`, 19 × `min-width: 961px`, and 1180, 1280, 1100, 960 |
| Distinct `z-index` values | 34 |
| Components and dialogs mounted by `GameScreen` | about 45 |
| DOM on the turn-203 map | 1,712 nodes, 137 buttons |

Thirty rules exist only to squeeze the layout under 700 px of height. That is the tell: the layout was drawn for a taller window and patched down to the real one.

## What is wrong, screen by screen

**The map and its panels**
- Three bars and two columns frame the map: top bar, leader ribbon, left panel (320 px wide, nearly full height for a unit or city), right sidebar (Victory race, This turn, Ping), and the minimap with lens tools.
- Things move when other things open. The minimap sits bottom-left until a panel opens, then relocates to the centre foot of the map. The forecast card is placed by a solver (`placeCard.ts`) whose rules fill a page of the UI skill, because there is no fixed place for it.
- The advisor is a card over the map ("Answer this first") that has to dodge the unit, the target, the sidebar and This turn. Most of the advisor rules in `legatum-ui` are about where the card may go.
- Selecting a unit that can be promoted opens a modal over the map before the player has seen the unit.
- The unit panel is a document: name, class, status, three stat rows, a legend ("Map: ▲ stronger · ▼ weaker"), a button grid, an Improve section, a Needs line and Disband. The four orders that matter are in the middle of it.
- The city panel is a long scrolling column in the same 320 px: yields, growth, the queue, then every buildable thing as a full card. Choosing a build means scrolling a list that covers the city's own tiles.
- The top bar wraps or compacts by rule (`data-compact`), with a priority order for what drops first.

**Pop-outs**
- The game menu is a text dropdown hanging from a hamburger in the corner.
- The lens control is a row of buttons plus a caret that opens a second menu, attached to the minimap that moves.
- Hover cards, tooltips, the tile card, the forecast card and menus are five different floating things with five looks.

**Dialogs over a dimmed map**
- Research, Diplomacy, the Score ledger, Cities, the Guide and the turn report are each a framed panel floating over a dimmed map, each with its own header, its own Close, its own tab style and its own width. Diplomacy is a dialog with a list, inside which is a card, inside which are boxed rows.
- At 1000×600 these dialogs take nearly the whole window anyway (Diplomacy is about 940 of 1000 px wide). The strip of dimmed map on each side buys nothing and costs a frame, a shadow and a scroll area.

**Before the game**
- The title menu is a framed card in the middle of the painting, covering its subject. Labels are tracked capitals.
- Single-player setup is a table of seats with select boxes: a form.
- The faction picker is a dense document: a gallery, then a sheet with several boxed sections that scrolls at 1000×600. Comparing two peoples means scrolling twice.

## Why it got this way

Each screen was added when its mechanic landed, as a panel or a dialog, and each was then fixed to fit 1000×600 on its own. Nothing was wrong enough to stop. The result has no fixed places: where a thing appears depends on what else is open, and every new thing needs rules about everything else.

## What to keep

- The Atlas look: paper, ink, hairlines, the serif display face, painted icons and miniatures.
- Every number has a breakdown on hover.
- Return walks the turn; one primary bottom-right.
- The leader faces with VP, top right, as in Civ.
- The full-screen moments (first contact, war, the score check). They are already the right idea.
