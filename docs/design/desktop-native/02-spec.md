# Desktop-native spec

For windows 961 px wide and up, played with a mouse and keyboard. Primary size 1000×600 (the maintainer's laptop window); also 1440×900. Tablets and touch on desktop are out of scope. The phone (under 700 px) has its own design in `docs/design/phone-native/`.

Frame ids in brackets, such as [`city`], name frames in `prototype/index.html`.

## 1. Five laws

1. **The map is the board; the chrome is its frame.** Controls sit on the edges of the window, as in Civ and Humankind. Nothing sits over the middle of the map during play.
2. **Fixed places.** There are three: the strip (top), the console (foot) and the rail (right edge, only when a list is needed). Nothing moves when something else opens. The minimap never relocates. A forecast, a promotion or an advisor line each has one place and is always there.
3. **One surface per job.** A unit or city is in the console. A list to choose from is in the rail. Anything bigger than that is a book: a full page under the strip. There are no framed dialogs over a dimmed map and no modal that opens from a selection.
4. **Hover explains, click commits, every control shows its key.** Hover never changes state. Every number explains itself on hover (pillar 5). A key cap is drawn on every control that has one.
5. **One primary, bottom right.** The ink block at the right end of the console is the turn's next step, always, on Return (pillar 9). A book's or plate's own primary is the one filled button on it.

## 2. Layout budget

| Part | 1000×600 | 1440×900 |
| --- | --- | --- |
| Strip | 32 px high, full width | same |
| Console | 104 px high, full width | same |
| Minimap (left end of the console) | 172 × 104 | same |
| Turn block (right end of the console) | 196 × 104 | same |
| Rail | 284 px wide, between strip and console | same |

Chrome is the same pixel size at both window sizes; the map gets all the extra room.

**Clear map floors**, asserted by e2e with `elementFromPoint` on a grid:

| State | Floor at 1000×600 | Prototype | Today |
| --- | --- | --- | --- |
| Turn, nothing selected | 75% | 77% | 56% |
| Unit selected (and aiming, forecast, promotion) | 65% (target 75%) | 77% | 28% |
| City selected, rail open | 55% | 56% | 28% |

At 1440×900 the prototype measures 85 / 85 / 69.

**Short windows.** There is no `max-height: 700px` variant. The layout is drawn for 600 px of height and gains map above that.

## 3. Kit

The Atlas tokens in `app/src/brand/tokens.css`, unchanged: paper, ink, hairlines, Cormorant for names and titles, Libre Franklin for everything else. Sentence case everywhere; no tracked capitals. No gilt except the advisor's ring and a new-VP box.

| Piece | Rule |
| --- | --- |
| Key cap | 16 px box with the key, on every control that has one. Return, Esc, letters, digits. |
| Slip | The one pop-out: paper, 1 px ink edge, soft shadow, 6 px padding, rows 30 px. Anchored to what opened it, opening away from the nearest window edge. Used for menus, the lens, number breakdowns, the hover detail of a list row, and the tile card. |
| Action button | 62 × 72 in the console: icon, label (two lines at most), key cap top right. One may be filled. Blocked ones are dashed with the reason as the second line. |
| List row | 40 px: picture, name, one line of what it does, turns on the right. Selected has an ink edge on the left. |
| Chip | A decision in the console: picture, kind, name. The current one is raised. |
| Table | Real tables in books: 42 px rows, numbers right-aligned, your row tinted. |
| Segments | A row of joined buttons for a choice of 2 to 4. Replaces select boxes. |
| Plate | A full-window moment: painting on the right, text and buttons on the left over ink. |

## 4. The strip

Left to right: Gold with income; Science; strategic resources (only those you have met); current research with its meter and turns [T]; then, right-aligned, the leader faces with VP (you first, ringed), and the menu.

- Every item opens its book on click (Gold → Cities, research → Research, faces → Victory race, a face → that empire in Empires) and its breakdown on hover [`hover`].
- The date and turn number are in the turn block, not the strip.
- When research is unset the item reads `Choose a technology` and is a decision in the queue.
- Width: at 1000 px with 8 empires, faces overlap by 6 px; unmet empires fold into `4 not met`. Resources drop to icons with counts first, then to a single `Resources` item with a slip.
- A faction's own readout (Egypt's tomb, Switzerland's Reserve) sits after the resources.

## 5. The console

Three parts: minimap, middle, turn block. The middle is whatever is selected; with nothing selected it is the turn.

### Nothing selected: This turn [`turn`, `turn-end`]
Chips for the decisions the turn is waiting for, in the order Return walks them: alarms first, then units needing orders, cities needing a build, research, offers. Three chips, then `N more` (opens the list in the rail). `Last report` opens the turn report in the rail. The turn block names the next decision; with none left it reads `End turn`.

With decisions left, `End turn` is still reachable (Shift+Return), and asks once, in the console, naming what is left.

### Minimap
Fixed in the bottom-left corner at every size and in every state. The lens label sits on its top edge and opens the lens slip [`lens`]: one choice (Default, Settle, Yields) and two switches (Resources, Grid), Yields keeps its key, Y. Ping, when you have a human teammate, is a small button on the same edge.

### Turn block
196 px of ink at the right end; when it waits for the connection it is disabled paper that names the connection instead (while the app reconnects, the next decision can still be opened). Top line: `Next of N` or `All done`, with Return. Middle: the decision or `End turn`, in the display face. Bottom: date and turn. In multiplayer it also shows who is still playing, and the timer. Waiting for others: `Waiting for Marcus` with `Take back` as a quiet link.

### Unit [`unit`]
Portrait (96 px), name, class and level, health and moves, strength; then up to five actions, lead first. The lead is the one `unitLead` picks today. `More` opens a slip with the rest (Sleep, Auto-explore, Rename, Disband). Reachable tiles are lit on the map; that is the Move control, and there is no Move button.

- **Move** [`move`]: hover draws the route and its turn markers. Click sets it: the console says what will happen and offers Move [Return] and Cancel [Esc]. Clicking the tile again confirms. Right-click orders it in one. Shift+click adds a stop.
- **Attack forecast** [`forecast`]: hovering or clicking a target replaces the middle of the console with the forecast: the verdict as a headline, both sides with health before and after, one line of why, `Why these numbers` (opens the full breakdown as a slip above the console), Attack [Return], Cancel [Esc]. The map shows the damage tag on the target. No card is placed on the map, so `placeCard.ts` and its rules go.
- **Promotion** [`promote`]: a unit that can be promoted shows `Promote` as its lead. Choosing is in the console: two or three cards with keys 1, 2, 3 and `Later`. Selecting a unit never opens anything by itself.
- **Aircraft** [`air`]: the same console; reach is a ring on the map. Strike, Recon, Guard, Rebase, Heal, with Upgrade and Disband under More.
- **Stacks**: a tile with several of your things (unit, city, aircraft) shows small tabs on the left edge of the console's middle; clicking the tile again cycles them, as today.
- **Several units selected** (Shift+click or drag): the console shows their portraits in a row and the orders they share.

### City [`city`]
Console: name, one line (capital, population, growth), four yields; what it is building with its meter; the next thing in the queue; Buy [B].
Rail: tabs Units, Buildings, Improvements, Wonders; a list of rows; a foot with Gold to spend, `Buy a tile` and `Automate`.

- Click a row to build it now (replacing the current build, with Undo in the console for that turn). Shift+click queues it. B buys the hovered or current item.
- Hover a row for its detail slip to the left of the rail: what it does in one sentence, its numbers, cost, buy price, upkeep. The slip never covers the rail or the console.
- Unavailable rows are grey with the reason in place of the description (`Needs Steel`) and sort to the bottom of their tab. The most advanced unit of a line is the row; an older one you can still build sits one line under it.
- The advisor's pick is marked with a ring and sorts first.
- The queue (up to 5) is in the console; drag to reorder, click × to remove.
- The city's worked tiles and yields show on the map while it is selected.
- **Choosing a tile** [`buytile`]: buying a tile, placing a wonder or an improvement closes the rail; candidate tiles carry their price or yield; the console states what the click will do and Buy [Return].
- Occupied and razing cities have no rail: the console states why and until when.

### Things that are not yours [`rival`]
A rival's city or unit, a camp, a natural wonder, a resource: the console describes it and offers the one relevant action (Talk to its owner, Show in the Guide). Terrain details are the tile slip on hover after a short delay, never a click.

### The advisor [`advisor`]
One line that sits on top of the console at its left, with your people's seal: the instruction, the key if there is one, and ×. The thing to click wears a gilt ring. It never covers the map beyond its own 30 px, so every rule about where the advisor card may go is deleted. Longer teaching (How to win) is a page in the Guide that the line links to.

### Alarms
A city under attack, a rival near victory or a broken treaty is the first chip in This turn, in red, and the turn block leads with it. The first time it happens in a game it is also a plate (section 8).

## 6. The rail

One rail, right edge, 284 px. It shows exactly one thing: a city's build list, the turn report [`report`], or the full list of this turn's decisions. It closes with Esc or when its subject is deselected. It is never open by default: with nothing selected the right edge is map.

The Victory race that lives in today's right sidebar is the leader faces in the strip plus the Race book. Pillar 4 (the race is always visible) is met by the faces: each shows VP, the leader is ringed in gilt, and a face pulses once when its VP changes.

## 7. Books

Research, Victory race, Empires, Cities, Army and the Guide are full pages under the strip. A 52 px spine on the left switches between them. Esc or `Back to the map` returns. Each has a head (title, a few facts), a body, and where it has actions a foot with one primary. Keys: T Research, C Cities, ? Guide, as today; the others open from the strip and the spine (section 11).

- **Research** [`research`]: eras left to right with a ruler of all nine across the top (click to jump). Known technologies are sunk with a green edge, available ones raised, locked ones dashed with what they need. Click researches now; Shift+click queues; queued cards carry their number. The side pane shows the hovered technology: what it gives, with pictures. The foot is the queue. At 1440 px four to six eras are visible.
- **Victory race** [`race`]: one table replaces the sidebar race, the rivals table and the score ledger: rank, empire, relation, VP as boxes and a number, then where the VP came from (Ages, Wonders, Capitals, Goal), army and cities. Unmet empires fold into one line. The side pane is `Your next VP`: the few things you can score next, each with the fact that says how far off it is. The foot carries the warning and the coalition action when a rival is close to winning.
- **Empires** [`dip`]: list on the left with relation chips; the selected empire as a leader screen: painting, standing, four numbers, what they would agree to now with one price each. Foot: Declare War… (quiet, left), Give Gold, Make a deal (primary). `Quick deals` is the second tab: the grid of empire by agreement.
- **Deal table** [`deal`]: the same page turned to a table. Agreement chips in the head; You give / They give; a live answer in the foot with `What would it take?` and Offer deal.
- **Cities** [`cities`]: a table: population, growth, four yields, what it is building, what is next. Click a row to go to the city. The foot's primary walks cities without a build.
- **Army** [`army`]: the same for units: class, level, health, strength, where, orders.
- **Guide**: the rulebook, with search. Opens at the page for whatever was selected.

## 8. Pop-outs and menus

- **Game menu** [`menu`]: Esc (with nothing selected) or the strip's menu button pauses to a page: a 320 px column on the left with your people, the turn and the save state; `Back to the game` as the primary; then Save to file, Load game, Load an earlier turn, Settings, How to play, Exit to title, as large serif rows. The map is dimmed behind it.
- **Settings** [`settings`]: opens as a second column beside the menu. Sliders and switches; no browser checkboxes.
- **Lens** [`lens`] and **breakdowns** [`hover`]: slips, as in the kit.
- **Confirmations** (replace a build, end turn with decisions left, exit): stated in the console or in the menu column with the safe choice focused. Never a centred dialog.

## 9. Moments

Full-window plates: painting on the right, text on the left over ink, one primary, Return. They replace the HUD while they are up.

First contact [`meet`], declaring War [`war`] (safe choice focused, consequences in rows), war declared on you, a world wonder [`wonder`], a new Age with the score check [`age`], peace talks, a rival near victory, a capital lost, victory and defeat [`victory`].

Small events (a city grew, a building finished, a camp cleared) are lines in the turn report and a brief mark on the map, not cards.

## 10. Before the game

- **Title** [`title`]: the painting edge to edge. The menu stands on the left over a paper wash: Continue as the primary with the save's facts, then Single player, Multiplayer, Load game, How to play, Settings. Sentence case.
- **Single player** [`setup`]: your people as a painting on the left with `Change people`. Opponents as faces with a − N + stepper; click a face to choose its people. AI level, Map and Teams as segments. Advanced (seed, turn limit, watch an all-AI game) is one line that unfolds. `Start game` is the ink block bottom right.
- **Choose your people** [`picker`]: every people along the top, one click each, arrow keys to step. Below: the painting with the name, one line of history and three ratings; then two columns that fit without scrolling at 1000×600: Strengths, Drawbacks, Goal; and Only they have (unique unit and building with their numbers), How rivals beat it. `Play as …` bottom right.
- **Multiplayer** [`mp`]: the same frame as setup. Seats are faces with a name and a state; the join code is in the head in lining figures.

## 11. Keys

Every key the Guide lists today keeps its meaning (`ui/GuideContent.tsx`, Controls): Return and Shift+Return, Esc, T Research, C Cities, L Turn report with [ and ], ? Guide, Y Yields, P Ping, E Auto-explore, I Automate, H Heal, B Found city, F Fortify or Sleep, R Ranged attack, U Upgrade, G goal action, V Auto-fire, Space Skip, Backspace cancel order, Shift+P Pillage, Shift+X Disband, A and D to answer an offer, Z Undo. A rewrite that drops one is a regression.

New in this design:

| Key | Does |
| --- | --- |
| 1 2 3 | Choose a promotion while the console offers one |
| B | Buy, while a city is selected (B stays Found city for a Settler) |
| R | Strike, for an aircraft (the same idea as Ranged attack) |
| Esc, with nothing selected and nothing open | The game menu |

The Victory race, Empires and Army books have no letter yet: V, D, A and G are taken. They open from the strip and the spine. Choosing letters for them is an open question for the build.

## 12. What is deleted

`placeCard.ts` and the forecast card; the advisor card's placement code; the left unit and city panels; the right sidebar (Victory race panel, This turn panel, rivals table); the minimap's relocation; the promotion modal; the dialog frames of Research, Diplomacy, Score ledger, Cities overview, Guide and Turn report; the game menu dropdown; the setup seats table; every `max-height: 700px` block.

## 13. Not designed yet

Multiplayer lobby list and joining by code; hosted-game notices; the load and earlier-turn pickers; the post-game report; observer playback; peace talks in detail; great works (India, Switzerland). Each follows a pattern above (book, plate or menu column) and gets its frame in the increment that builds it.
