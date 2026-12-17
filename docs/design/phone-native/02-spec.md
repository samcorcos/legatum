# Legatum on a phone: zero-base design spec

Date: 2026-12-15. Issue 2008. Status: approved by the maintainer on 2026-12-15 (`docs/design/decisions/2026-12/15-phone-native-zero-base.md`). Built in the increments of `03-plan.md`.

Prototype: `prototype/index.html` (every screen, at 390×664 and 320×568). Each section below names its prototype screen in brackets.

## 1. Premise

Design as if the desktop game did not exist. The phone game is a hex map with instruments on it. It shares the game state, the orders, the engine and the map renderer with desktop, and nothing else: no desktop component, no desktop stylesheet, no `@media` override.

Tacticus gives the feel (map first, numbers on the hex, tap again to commit, one line of teaching). The look is Atlas: paper, ink, hairlines, Cormorant titles, Libre Franklin numerals, painted art. Every colour is a `tokens.css` value. No brass, no glow, no gradients on chrome.

## 2. Five laws

1. **The map is the screen.** It runs edge to edge under everything, including the status bar area. Chrome floats on it. No element spans the full width except a tray or a sheet.
2. **One bottom surface.** The thumb zone holds exactly one of: the command cluster, a tray, a sheet. Selecting something replaces the cluster; it never stacks on it.
3. **Orders are given on the map.** Anything with a tile or a target is chosen by tapping it, priced on the tile, and confirmed by tapping it again. A tray names what will happen; it never hosts a confirm card.
4. **Icon and number, tap to explain.** A stat is an icon and a figure. Tapping any icon or figure opens a slip with the name, the one-line rule and the breakdown (pillar 5). Sentences live in slips and pages, not in trays.
5. **One filled button.** Each state has at most one ink-filled control, in the lower third. Everything else is paper with a hairline.

## 3. Kit (`app/src/mobile/kit/`)

Nine parts build every screen.

| Part | What it is | Size |
| --- | --- | --- |
| **Plaque** | Floating capsule, paper, 1 px ink edge, soft shadow. Holds icon + number groups | 36 px tall, 44 px tap height |
| **Medallion** | Floating round button with an engraved double ring | 40 px visual, 44 px tap; turn medallion 54 px |
| **Coin** | Small round resource chip with a count badge | 32 px |
| **Orb** | Round action button with a 12 px label under it; one may be ink-filled | 48 px in a 64 px column (58 px at 320) |
| **Tray** | The floating bottom surface: 8 px from each edge, 18 px corners, opaque paper. No handle, no brass edge. × top right, tap the map to dismiss | 68 to 252 px |
| **Sheet** | Edge-attached bottom surface over a dimmed map for lists and offers. No handle. × top right, tap the dim to dismiss | content height, max 70% (report 86%, menu 88%, unit page 80%) |
| **Page** | Full-screen paper. 52 px nav row (back chevron left, serif title), body, optional dock with the one primary | full screen |
| **Slip** | Tap-to-explain popover anchored to what was tapped | max 280 px wide |
| **Toast** | One-line teaching strip with the people's seal and × | 38 px |

Shared pieces: `Stat` (icon + number), `Meter`, `Pips` (reuse `ui/vpParts` logic), `Segmented`, `Switch`, `Slider`, `Row` (52 px list row: art, two lines, value or chevron), `Tag` (on-map number), `ConfirmMark` (on-map ✓).

Type: titles Cormorant 600 at 22 to 38 px; body Libre Franklin 13 to 15 px; nothing under 12 px; numerals always lining and tabular. Sentence case everywhere.

Motion and touch follow `premium-mobile-feel`: 1-frame press state, `feel.select()` on selection, `feel.commit()` on a confirmed order, `feel.turnResolved()` at turn end; trays slide 160 ms, pages push 240 ms, none under reduced motion.

Safe areas: the top row sits at `env(safe-area-inset-top) + 8px`; trays and docks add `env(safe-area-inset-bottom)`.

## 4. Pixel budgets

Measured from the prototype. "Clear map" is the share of the screen under no chrome. The 390 column is the gate; the 320 column must not fall more than 8 points below it.

| State | Floor | 390×664 | 320×568 |
| --- | --- | --- | --- |
| Map, your turn [`hud`] | 70% | 87% | 83% |
| Victory hold + alarm [`hud-hold`] | 70% | 86% | 81% |
| Teaching toast up [`toast`] | 70% | 85% | 82% |
| Unit selected [`unit`] | 65% | 74% | 70% |
| Ranged unit, targets priced [`targets`] | 65% | 70% | 62% |
| Combat forecast [`forecast`, `siege`] | 65% | 69% | 62% |
| Air wing selected [`air`] | 65% | 70% | 64% |
| Aiming: move, strike, tile [`move`, `strike`, `buytile`] | 65% | 84 to 87% | 81% |
| Lens capsule open [`hud-end`] | 70% | 85% | 80% |
| Promotion [`promote`] | 65% | 69% | 59% |
| City selected [`city`] | 50% | 58% | 51% |
| Build detail [`build`] | 50% | 60% | 53% |

Heights as measured in the prototype at 390: top row 36 px at y 8; supply rail 32 px coins from y 54; command cluster 54 px at bottom 10; toast 38 px; aim strip 68 px; unit tray 156 px (170 px when orbs carry a second line); forecast strip 180 px; promotion tray 192 px; build detail 237 px; city tray 252 px (the built city tray, measured 2026-12-16, is 205 to 245 px with the advisor's line and the detail 237 to 250 px). These are ceilings: a tray that grows past its figure fails the clear-map check.

Top row width at 390: treasury 109 + race 132 + research 40 + menu 40 + three 6 px gaps = 339 of 374 (hold state: 96 + 145 + 80 + 18 = 339). At 320: treasury drops income and shortens Gold to `1.2k` (64) + race 120 + 80 + gaps = 279 of 304. The tomb readout and other faction readouts join the supply rail, not the top row.

## 5. The map and its instruments

### Top row [`hud`]
- **Treasury plaque** (top left): Gold icon, treasury, income in green or red. Tap: slip with the income breakdown. Science per turn is not on the map screen; it is on the research slip and the Research page. A rate you cannot spend does not earn a permanent slot.
- **Race pill**: VP icon, yours of the target, then the leader's seal and VP when another empire leads. Tap: Victory race page. The spoken label keeps the full sentence.
- **Research medallion** (right): the current technology's painting, a Science-blue progress ring, turns left as a badge. No research chosen: accent badge `!`. Tap: Research page. Long name in the slip.
- **Menu medallion** (far right): opens the menu sheet.

### Supply rail [`hud`]
Strategic resources are coins down the left edge under the treasury, one per resource you can see, with the spare count as a badge. A shortage rings the coin red with a red `0`. Tap: the "where it goes" slip. Faction readouts (Egypt's tomb) are coins here too.

**Built in `app/src/mobile/shell/Readouts.tsx`** (2026-12-17, issue 2137): a faction readout heads the rail as a plaque the height of a coin, an icon and a figure with the share done as a hairline under it: Egypt's `6/15` while the Royal Tomb work is on. A tap opens the slip with the name, the rule and the full count. Switzerland's Reserve counts the treasury's own Gold, so it is no plaque of its own (it would repeat the coin and the figure): the treasury plaque adds the target, muted, after the figure (`60/5k`; dropped at 360 px and narrower, and at 375 during a rival's hold, so the race pill never squeezes), the share as a gold hairline under it, ringed green once held, and the Reserve's lines, under their own heading, in the treasury's slip (`mobile/shell/Hud.tsx`; PR 2150 review). The words are `app/src/factionReadouts.ts`, shared with the desktop readouts.

### Victory hold and alarms [`hud-hold`]
- A live hold turns the race pill accent red: the holder's seal and `wins in 6 turns`. The Next plaque's first stop becomes the hold alarm.
- An alarm (city under attack, city about to be bought) is one red chip under the top row, one line, and it goes to the place. It is never a card. It is also the first row of This turn.

### Command cluster [`hud`, `hud-end`]
- **Turn medallion** (bottom left): the turn number, with the count of pending decisions as an accent badge. Tap: This turn sheet.
- **Next plaque** (bottom right, ink): the portrait of what needs you and its name, `Next / Field Cannon`. Tap: selects it and centres the map. When nothing is left it reads `End turn` and one tap ends the turn.
- Ending with decisions pending is `End turn anyway` in the This turn sheet: first tap arms it (`Tap again to end turn`, accent, disarms after 4 s; online it reads `Ready anyway`, then `Tap again to be ready`), second tap ends. No dialog.
- Online: the plaque reads `Ready`, and the medallion badge counts players still planning.

### Map tools [`hud-end`]
Two medallions on the right edge above the Next plaque: Lens and Map (minimap). Lens opens a three-way capsule beside it (Default, Settle, Yields). Ping joins them only with a human teammate. A Settler selects the Settle lens by itself and it clears when the Settler is put down. Tools hide while any tray or sheet is open; a Settler's tray brings its lens with it.

**Built in `app/src/mobile/shell/MapTools.tsx`** (2026-12-17, issue 2137): a column of medallions on the right edge, glyphs only (no words under 12 px): the world map at its foot, Ping above it with a human teammate (pressed while armed, its aim the `Tap a tile to ping it` notice with ×), and the map's Lens on top (still the map's own `LensSwitcher`, drawn as a 44 px layers medallion with an accent dot when Settle or Yields is on; its name stays the spoken label, and Settle's key is a short slip of its own above it, the bar and `Tap a tile for why`, never wider than the screen). A teammate's live ping is a one-line notice (`Teammate's ping`, Go, ×; the name in Go's label), not a medallion, and it stands above the open Lens sheet like any surface at the foot. The column hides as one unit under any bottom surface (a tray, a sheet, the tile card, the open Lens), except Ping while its lesson shows (PR 2150 review). The world map is a sheet the width of the screen over a dimmed map: the minimap edge to edge (`map/Minimap.tsx::MinimapCanvas`, the desktop's drawing), its key under it; a tap moves the map there and puts the sheet away on the tap's click (gone on pointerup, the click would land on the medallion under it and open it again). Not built: the Lens's three-way capsule (the Lens still opens the map's own short sheet).

### Map marks drawn by the renderer
These are canvas work in `app/src/map/`, switched on by the touch presentation, not DOM overlays:
- reachable tiles: pale wash with a paper edge;
- units that still need orders at full colour, units with orders at 70% with no ring (Tacticus `t038`);
- target hex: accent edge and wash; **tag** above it with the damage (`−31`), ink with ✕ when it destroys, `Walls −28` for a city;
- route: accent dotted line;
- **confirm mark**: an ink disc with a paper ✓ and a pale halo on the tile to tap again;
- prices on purchasable tiles.

## 6. Teaching [`toast`]

One line, 38 px, at most 8 words plus inline icons, headed by your people's seal, closed by ×. It sits above the command cluster by default and moves under the top row when its target is in the lower third. The thing to tap carries the gilt advisor ring on the map or on the control. No title, no body, no `Not now` link, no `Turn off` (that is in Settings). One lesson per turn at most; a lesson appears on the turn its rule first changes a decision. There is no people introduction wall on a phone: `Play as …` drops to the map with a two-second name plate.

**Notices, built in `app/src/mobile/shell/Notices.tsx`** (2026-12-17, issue 2137): every notice the desktop draws as a toast or an overlay is one pattern in the shell: a line (38 px) or, when it holds an action or runs long, a short plate whose action wraps under its line (two lines at 390, three at 320), icon first, paper buttons only. It stands just above whatever is at the foot (the command cluster, a tray, a sheet, the advisor's line; `MobileShell` publishes `--m-note-bottom`), stops short of the map tools column, and never climbs over the top row. A refused order (red icon, × to dismiss, its text flowing under both so the longest real refusal keeps to three lines at 320; #2131: it no longer covers the city tray or the city alarm), G17's line with Undo (stepping back while your city's tray carries it in its status line), the autosave failure (`Not saved in this browser.`, `Save to file`, ×), the engine at work (`Ending turn…`, taps held until it is done, the Training AI's search as a plate with its progress), the Ping aim, and a teammate's ping (`Teammate's ping`, Go moves the map there and names who pinged in its label, ×). Every surface covering the foot (a tray, a sheet, the world map, the open Lens, the tile card) is in the placement list, so a notice is never under one; the longest engine refusals (113 characters) run past three lines at 320 and are never cut. The desktop's `GameErrorToast`, `DecisionNotice`, `SaveNotice` and `BusyOverlay` are not mounted in the shell; the live feedback pill (off on phones) and the observer bar (observers keep the older layout) never are. The top row stays live over a sheet's dim, so the race pill opens the race in one tap over the Cities list or This turn (#2131), and the race page then covers the sheet until its back control (`Back to Cities`, `Back to This turn`) returns to it.

## 7. Units

### Unit tray [`unit`]
156 px. The unit's painted miniature (76 px) breaks the tray's top-left edge. Row 1: the faction's own unit name, ×. Row 2: health meter + number, move pips, strength, battle tally. Row 3: up to five orbs.

Orbs by rule: the first is ink-filled only when it is actionable now (`Promote`, `Ranged Attack` with a target in reach, `Found city` when legal). Idle orders (`Fortify` or `Sleep`, `Skip turn`, `Heal`, `Explore`) stay paper. A blocked orb is dashed with its 2 to 4 word reason under the label (`Needs Iron`) and its slip says the rest. Move has no orb on the tray: the reachable tiles are the control (the Unit page has a Move orb for a player who looks for the word).

A unit with orders shows them where the stats were (`Moving to 2 tiles NE of Neuchâtel · 2 turns`) with a `Cancel order` orb.

Every order the unit card offers today has a place on the tray or, when the five orbs (four orders and `More`) are full, at the foot of the Unit page (`trays/unitOrbs.ts::splitOrbs`: a queued order's `Cancel order`, a red Disband, `Fortify` or `Sleep` and `Skip turn` never leave the tray; the situational orders, `Pillage`, `Explore`, `Auto-fire`, `Join` a campaign, `Retire` and a dashed Upgrade or Siege, go to the page first); `More` (the last orb) opens the Unit page for the record, renaming and rules text, and for the orders that did not fit. The orb rules, in the order `unitLead` already ranks them:

| Case | What the tray shows |
| --- | --- |
| **Upgrade** (`UpgradeUnit`) | An orb labelled `Upgrade` whenever the unit has an upgrade, its Gold cost under the label. Blocked, it is dashed with the short reason under it (`Needs Steel`, `No spare Iron`, `Not in your land`) when the tray has room; on the Unit page a blocked upgrade is no orb but a sentence in the rules text naming the target (`Upgrades to Howitzer: needs Steel.`). It is filled only when it is the unit's lead. |
| **Siege** (`UpgradeSiege`) | A `Siege` orb on a unit that can take the siege upgrade, its Gold cost under the label, with the same blocked rules. |
| **Campaign** | `Join`, with the target city's name under it (`Sardis`), on a unit that can join or start a campaign; a member has `Leave campaign`, the city under it. An orb that commits a unit to a target names the target under its label. |
| **Bankruptcy** (`DisbandUnit`) | When next turn's Gold is negative and this unit is the one the game will disband, a red line replaces the stats (`Next turn −12 Gold: this unit will be disbanded`) and a red `Disband` orb leads. This turn lists it as `Treasury`, and the Next plaque stops on it. Once queued the line reads `Disbands at turn end` and the orb is pressed; tapping it again cancels. |
| **Occupation lock** | A garrison holding an occupied city while its former owner still fights: the stats row is replaced by `Garrisoning Sardis until Peace with Persia`, and the tray has no Move, Ranged Attack, Fortify or Disband orb. Reachable tiles are not lit. The one orb is `Skip turn`; the slip says what ends the lock (Peace, or that empire's elimination). |
| **Doomed under city fire** | A unit that city fire destroys before anyone moves: a red line (`City fire destroys it this turn`) replaces the stats, and the only orbs are the ones that can still matter, `Upgrade` when the upgrade saves it (filled) and `Ranged Attack` as a last shot. No Fortify, Sleep, Heal or Skip. |

### Move [`move`]
Tap a lit tile: route, confirm mark, and the tray shrinks to a 68 px aim strip: `Move 2 tiles NE of Neuchâtel / Arrives this turn · tap the tile again`, a `Confirm` button, ×. Second tap on the tile or `Confirm` queues the order. Tapping another tile re-aims. Warnings from the move forecast (city fire, a later-turn arrival) replace the second line in red; a move that cannot be saved has no Confirm.

### Attack and the forecast [`targets`, `forecast`, `siege`]
Selecting a unit that can attack tags every legal target with its damage at once. The orb reads `Ranged Attack` (one word for one action: the strip's button says the same).

Tap a target: confirm mark on it and the tray becomes the forecast strip (180 px):
- headline in words, coloured by its own claim (`You will destroy the enemy Samurai`);
- two columns, yours and theirs: name, relation badge, `Health 100 → 63`, `−37 health` in red; for a city, `Walls 200 → 162` first, then health;
- `Why? Strength 48 vs 30` opens the breakdown page (strength tables, notes, odds wording as the forecast rules require);
- `Attack`, the one filled button. Tapping the target again does the same.

"No attack this turn" cases show that headline and no fight numbers, as the forecast rules already say.

Built in `app/src/map/targetTags.ts` and `app/src/mobile/trays/ForecastStrip.tsx` (2026-12-16, issue 2112). Tags, strip and the desktop card read one model, `app/src/forecastModel.ts` (moved out of `ui/ForecastCard.tsx`). A War declared this turn counts at once (#2099): its targets are tagged and the strip and air tray forecast them, through `warForecast` in `targetTags.ts`, as the hover and the desktop cards do. Tags are worked out once per selection and order change, the nearest 12, and drawn static, so Map animations off changes nothing; they take the place of the selected unit's strength cue. A tag on a city sits above its banner, so the name stays readable, and no tag sits under the shell's floating chrome (below or beside the hex instead, or not drawn). The number is the health the defender loses (past a city's Walls, its health share; `Walls −28` while the hit stops at the Walls), `−44 ✕` in ink when it destroys, red on paper with `▼` when your unit is lost (both destroyed: `▼ −44 ✕`), `Stopped` in ink on paper when an Air Defence stops a strike the plane survives (`▼ Stopped` when it is shot down), and a bombardment of a city nothing defends shows `−<population lost>`, or `✕` when it destroys. The strip's headline is the desktop card's (win, loss, holds; the rules have no retreat). The button names the attack: `Attack`, `Ranged Attack`, `Bombard`, or `Confirm` for a route that lands on a later turn; an attack your unit cannot survive to make has none. A Celtic capture reads `You will sack Vestige` with the line `The city burns: +120 Gold.`, and no occupation warning, since a burnt city has no garrison (an original capital cannot be razed, rules 160). Retaking a city you founded says it comes home whole, as the desktop card does (#2105): `It keeps its full population (you founded it).` with a capture, or `If you take it, Lugano keeps its full population (you founded it).` while it holds. One warning line (a route that halts, the last-city revolt, the occupation lock, an exposed winner) sits above it. `Why?` opens the Why sheet (× backs out to the unit tray).

Built in `app/src/mobile/trays/WhySheet.tsx` on the pure `app/src/forecastWhy.ts` (2026-12-17, issue 2142), in place of the desktop card in a sheet; the desktop card takes its lines (which show, and their words) from the same module's `forecastLines`, so the two never disagree: Health first (yours, the city's Walls, then the defender's, each `100 → 96 −4`, and Sparta's exact kill heal as `40 → 20 → 100`, else its general rule as a note, as on the desktop card, #2113), then each side's strength as a total and icon + number rows (the unit, its rank, wounds, terrain, Walls, supply); a city fight adds `The whole fight at <city>` (city health and garrison) and the city's return fire; then what changes the decision as emblem rows (city upkeep if you take it, the occupation lock, sack, a goal city, homecoming, the Walls rule), then the short rules. With only this attack on a city, its garrison joins Health and whether it is captured sits under it; the whole-fight block shows only when other attacks share the target. The pair of strength columns stacks under 340 px. The air tray's strike strip uses the same sheet. A tap on a target at Peace (a unit or city of an empire you are at Peace with, a War not already queued) opens the race page's war plate (`WarPeacePlate` through `promptWar`, with `warForecast` and `withQueuedWars`), never the tile card. Its first row says what the attack does, as the strip would once at War (`War starts now. Your Spearman attacks their Scout: Scout destroyed, you lose 12 health.`, `warPlate.ts::warAttackOutcome`). `Declare War and attack` queues the War and the attack (a ranged unit in range queues the shot), `Keep the Peace` queues nothing. The occupation warning is one line (`Your unit stays in Nara as its garrison until Peace with Greece.`, `forecastWarnings.ts::occupationLockShort`), and the strip names a side by its unit (`Spartan Hoplite`, not `Your Spartan Hoplite`), so neither truncates at 320 px.

### Air wing [`air`, `strike`]
An aircraft is a unit and uses the unit tray: `Fighter · Based in Lucerne`, its reach drawn as a ring on the map, orbs `Strike`, `Recon`, `Guard`, `Rebase`, `Skip turn`, and by state `Heal`, `Upgrade` and `Disband` (rules below). `Strike` arms targeting: every target in reach is tagged, the tray becomes an aim strip (`Tap a target to strike / 3 in reach`) with a `List` button for targets off screen (a sheet of rows: target, empire, relation badge, damage). A tap on a target shows the forecast strip with the interception line.

- **Heal**: offered to a damaged aircraft; it leads (filled) when the aircraft is hurt and has no target in reach. Under the label, `+N a turn`. Pressed while it is healing; tap again to stop.
- **Upgrade** (`UpgradeAircraft`): an orb with the target's name and Gold cost. A Biplane has two targets (Fighter, Bomber): the orb opens the tray's choice view, two cards side by side as in Promotion, each with its painting, role line and the supply it uses (`Uses 1 Oil`). A blocked upgrade is dashed with its reason.
- **Disband**: on the tray's `More` view as a red text button with what it frees (`Frees a hangar slot and 1 Oil`), armed by a second tap. It is not an orb, so it is never beside Strike.
- **Unsupplied**: an aircraft short of its Oil or Silicon shows its strength in red with `−50%` and the line `No Oil: half strength` in place of the base line; the missing coin on the supply rail is ringed.
- **Recon aiming**: `Recon` arms an aim strip (`Tap a tile to scout / you will see 2 tiles around it`); candidate tiles are those in range, with no damage tags. A blocked Recon is a dashed orb with its reason.
- **Targets at Peace**: strike tags are drawn only on empires you are at War with. A unit or city of an empire at Peace in reach carries its relation badge and no damage tag; tapping it opens the race page's War plate (`Declare War on X?`, section 11; built 2026-12-17, issue 2142, see the forecast's built note), never a forecast and never the tile's slip. The plate's `Declare War and attack` queues the War and the strike, `Keep the Peace` queues nothing. No tap on the map starts a war without that answer.

Built in `app/src/mobile/trays/AirTray.tsx` (2026-12-16, issue 2112), differing from the plan: tapping an airbase opens a tray of its aircraft as compact rows (painting, name, status line, health meter and number, one pip for this turn's order), the selected one pressed, × on the first row. The orbs under them come from `app/src/airWing.ts::airChoices`, shared with the desktop `ui/AirWing.tsx`: Promote (filled while a perk waits), Strike with `3 targets`, Heal, Guard, Wait or Sleep, Skip turn, Recon, Rebase; the first four, then More, which opens the air wing page (below). Strike arms the aim line (`Tap a target to strike / 3 in reach · Bomber from Phaleron`, List, ×) and tags the targets; the first tap on one opens the strike strip (the forecast strip, `Strike` filled), and a second tap or `Strike` gives the order; the next aircraft in the same hangar whose order is still free is then selected (else the next decision, as for any order). A row's status says `Ready` without the count: the Strike orb carries it. The List sheet's rows give target, empire, relation badge, distance and bearing, the result and its tag; a row at Peace opens the War prompt. A perk waiting goes to the promotion tray, as for a land unit.

The air wing page is built in `app/src/mobile/pages/AirWingPage.tsx` (2026-12-17, issue 2142), in place of the desktop `AirWing` card. It takes the tray's place as a sheet like the unit page (up to 80%): painting, name with Rename from rank 3, `Based in Astra`; tiles for Health, Range, Strength, Hangar and Supply; the status line; perks and record; the hangar's other planes as rows; Rebase as rows of cities in range; the tray's orders past its fourth orb (Recon; Rebase only when there are no Rebase rows, one control per action) then Upgrade as orbs at the foot (`airWing.ts::airUpgrades`, shared with desktop), so the advisor's Recon ring moves from More to the page; Oil shows as a cost (`−1`); a rules paragraph (`Strikes up to 8 tiles from Astra, +24 against city health…`); Disband as red text armed by a second tap (`Frees a hangar slot and 1 Oil`), and a queued disband reads `Disbands at turn end · Keep it`. A strike on an empire you will declare War on this turn reads `Strikes when the War begins`. When the race page closes after a declaration, the air aim is cleared, so a land unit's aim and the map's tags are not left on the plane's.

### Promotion [`promote`]
The tray becomes the choice, within the unit tray's budget (at most 192 px at 390). The miniature stays; the title reads `Promote Hoplite` on one line (18 px at 320, up to 22 px at 390); under it one quiet line, `Free: it still acts. Kept when it upgrades.` (for the third perk, `Free: it still acts. The unit earns a name.`); two or three perk cards sit side by side with the perk's name and its one line, and say `Tap to pick`. Tap a card to select it: it is marked in ink with a check and carries `Choose`, the tray's one filled button; tap the card again or `Choose` to take it. There is no foot. On the turn-203 save it is 187 px at both sizes, picked or not, leaving 60.6% of the map clear at 390 and 52.2% at 320, against the unit tray's 65.2% and 57.5% there (that save's alarm, reserve and city column cost about 6 points before any tray): it costs no more over the unit tray than the prototype's. The unit stays visible on the map. Naming ceremonies stay full-screen moments. Built in `app/src/mobile/trays/PromotionTray.tsx` (2026-12-16, issue 2053): it opens by itself when a unit with a perk waiting is selected, and from the Promote orb, This turn's row and Next; × or a tap on the map puts it off for the turn (no `Later`). Aircraft use the same tray since issue 2112, so the old promotion card no longer mounts in the shell. Which promotions wait, the tier and the naming rule come from `app/src/promotionChoices.ts`, shared with the desktop card.

### Unit page [`more`]
Built in `app/src/mobile/pages/UnitPage.tsx` (2026-12-16, issue 2053), a sheet behind the tray's More: miniature, name with Rename, the class in words; stat tiles (`pages/unitFacts.ts`); rank, perk chips and the battle record's tally marks in words; a short rules paragraph (`app/src/unitNotes.ts`, shared with the desktop card); an `In <city>` row. Orders that did not fit the tray's five orbs (`trays/unitOrbs.ts`, which ranks every order the old card offered) sit as orbs at its foot, Move first (the page's only: on the tray the tiles are the control; it sets the map aiming and the page closes), then Disband as red text armed by a second tap. A blocked order has no orb on the page: the rules text says what it would do and why not now. The page may grow to 80% of the screen (`.m-sheet.m-unit-page`), over the kit's 70%, as the report (86%) and the menu (88%) do: the map behind it is not in use. A campaign member's page carries a campaign section (`app/src/mobile/campaigns/Campaigns.tsx`, 2026-12-17, issue 2142): the head `Campaign against Thessalonica` (`Begins at turn end`, then `Turn 3`), the stage track (March, Gather, Assault, Taken), the stage line past March (the track alone names March), the army as rows (this unit first, health) and the target city with its defence, then `Call off`, red text armed by a second tap. The campaign offer and the dispatches (stalled, fallen with `Next: Berea`) are phone plates in the same file, mounted by the shell, so `GameScreen` no longer mounts `CampaignLaunch` or `CampaignDispatch` under it; their words are `app/src/campaignView.ts`, shared with desktop `ui/Campaigns.tsx`. This turn lists each campaign as its own row under `Campaigns` (`Marching · 3 units`), which selects its first unit.

## 8. Cities

### City tray [`city`]
252 px. Row 1: city name (tap for the City page), four yields as icon + number, ×. Row 2: what it builds now with a Production meter and turns. Row 3: a four-way control (Units, Buildings, Improvements, World wonders). Row 4: art cards, 92×112, each a painting, a name and `cost · turns`. The advisor's pick is first and ringed. A unit short of a resource is a dashed card that says `Needs Niter`. The row scrolls sideways within a kind; the fourth card is always cut by the edge so the scroll is visible.

An idle city opens with the tray already on the advisor's kind.

- **Improvements** is its own kind: Farms, Mines, Pastures, Oil Wells and the rest, plus repairs to pillaged tiles. A card shows the improvement's art, the tile it goes on (`Hills SE`), what it adds, and turns. A strategic deposit's card carries the resource coin and `+N supply`. When several tiles can take the same improvement the card reads `Mine · 3 tiles` and its detail offers `Queue all 3`. Choosing where is on the map (Tile choices, below).
- **Walls under attack**: when the city has been attacked and cannot work on its Walls, row 2 shows the note in red with the alert mark (`Walls cannot be built while the city is under attack`) and the Walls card is dashed with `Under attack`.
- **Occupied or razing cities** have no build rows. The tray is rows 1 and 2 only: the name, yields, and one status line (`Occupied: no production until Peace with Persia`, or `Being razed: 3 turns left`), 120 px.
- **Rival cities**: a tap opens a short tray (name, owner with relation badge, Walls and health). For Byzantium, an eligible bordering rival city adds the one filled button `Buy Nicaea · 640 Gold` with the treasury before and after; queued, it reads `Buying Nicaea at turn end` with `Undo`.

Built in `app/src/mobile/trays/CityTray.tsx` (2026-12-16, issue 2060; reworked after the UI review of PR 2061) for your own cities; a rival's or a teammate's city still opens the older sheet. It differs from the plan above: there is no four-way control, since one sideways strip (`trays/cityCards.ts::buildCards`) ranks the advisor's or the Hard plan's pick first (`app/src/cityBuildPick.ts`, shared with the old layout's `PhoneNextBuild`), then what can start (buildings, improvements, wonders, then units, then projects), then dashed cards that say why not (`Needs Niter`, `Not yet`, `After Forge`). What the city is making is not a card: it is row 2, whose second line also names what follows (`3 turns · then Forge and 2 more`); there is no queue row, the queue is managed on the page. Units follow the unit-line rule: one card per line (the best buildable, then a newer unit short of supply right after it); older units are on the page only, under their line. A card is 92 px wide (about 3.6 show at 390), a 36 px painting, its name, and icon + number (cost and turns, or a project's rate). Row 2's status says why the head of the queue waits (`Waiting: needs Iron`, `Waiting: under attack`). One status line above it, the most pressing first: what just happened with Undo (G17; the floating notice steps back while the tray is up), occupied, refused, being razed, under attack or enemies closing, a wonder lost, a purchase waiting for turn end. The quiet `City ›` link ends the yields row with a 44 px target. An idle city's title is `Choose what Bern builds`, with no build row under it. Measured (2026-12-16): 205 px idle with the advisor's line, 245 px with a build, a queue and the advisor's line on turn 1, and 210 px for a late city with a build and a queue (the late save shows no advisor line; about 240 px with one); clear map 58.9% and 51.5% on turn 1, 58.3% and 49.8% late, at 390 and 320 (the e2e asserts 252 px and the clear-map floors of 50% and 42% on these states). While a tile is chosen on the map, the tray steps back to one aiming line with Cancel (`CityAim`). Orders go through `trays/useCityOrders.ts`, which also turns a wonder's map pick into its order.

### Build detail [`build`]
Tapping a card swaps the tray's content: back chevron, name, class badge, a 96 px painting, cost and turns, upkeep in red, the unit's own stats, one line of effect. Three buttons: `Build` (filled), `+ Queue`, `Buy 207`. Under them the treasury before and after a purchase. `Queue all N` appears as a text link when it saves a tap.

Faction economies change this view, as they do on desktop:
- **Inca** have no Gold: no `Buy` button and no treasury line; costs read in Production only.
- **Egypt** builds with surplus Food: cost and the meter read in Food, with the Food icon, and the Buildings kind includes `Grow` as its first card.
- **Switzerland** and anyone else with a changed price shows the changed number; the slip says why.

Built in `app/src/mobile/trays/BuildDetail.tsx` (2026-12-16, issue 2060): back chevron, name, × in the head; an 84 px painting beside the class in words, icon-and-number tiles (`cityCards.ts::detailFacts`) and one line of effect. While the city is idle, `Build` is the one filled button; while it is making something, `+ Queue` is filled and `Build now` (which sets the work in progress aside) is quiet: the filled button is never the destructive one. `Buy <N>` stays quiet, and Build now or Buy names what happened with Undo (G17) in the tray's status line. The tiles are icon + number only (the word is for screen readers and in the tap's tip). The line under the buttons says why a build cannot start (red), or what buying leaves in the treasury (muted). A build not available yet shows only that line and Back, unless what it needs is already queued: then it reads `After Forge` and offers `+ Queue` behind it. A unit's class line names its line (`Melee line`, `Ranged`, `Mounted`); Walls upgrades read `Upgrade Alpine Redoubt` with `+10% Walls health` under the name. Measured: 237 px at 390 and 250 px at 320 (the effect on two lines) with the advisor's line.

### Tile choices [`buytile`]
Buying a tile, placing a wonder and placing an improvement use the map: candidate tiles are dashed with a price tag, tap one for the confirm mark and an aim strip (`Buy Hills SE of Thun · 75 Gold / +2 Production worked next turn`), tap again or `Buy`.

Built in `app/src/mobile/trays/TileAim.tsx` (2026-12-16, issue 2111) for buying a tile and placing a world wonder (an improvement's tile is still chosen by its card). While the city's placement mode is open (the store's `place`, the desktop's own), the city tray steps back to one short tray: before a tap it says `Tap a priced tile` over the city page's price line, `From 60 Gold (you have 1,226)` (a wonder: `Tap a marked tile for the Library of Alexandria` over `Build in Bern · 3 tiles to choose from`), with a quiet Cancel and nothing filled. A tap on a lit tile only previews it (`place.preview`; the map draws the confirm mark on it, `map/confirmMark.ts`: an ink disc with a paper ✓ and a pale halo over the terrain, with the tile's edge in ink and its price chip kept, still and not a fill; a tile the treasury cannot pay gets a red ring without the ✓; it plays `feel.preview()`. The move and attack aim reuse the mark): the tray names it (`Buy Hills (Iron), 2 tiles NE` with the price as Gold icon and number, or `Library of Alexandria: Plains, 2 tiles NE`), says what it adds or gives up and `tap the tile again to buy`, and carries the one filled button (`Buy`, `Build` or `Queue`) and ×. A tile the treasury cannot pay is previewed too, with the shortfall in red (`You need 64 more Gold`) and Buy off. A wonder site says what it gives up as plain amounts (`Gives up 2 Food`). With the advisor's lesson on that tile, a preview moves its last step to the tray's button (`Tap Buy.`, `Tap Build.` or `Tap Queue.`). A second tap on the same tile, or the button, orders it through the same `map/tilePickers.ts::pickerClick` as desktop; a tap anywhere else cancels, as before. A second tap never zooms the map while a tile is being placed. The shell opts in by opening placement with `preview: null`; the desktop and the old phone layout still order on the first click. The words come from `trays/tileAimText.ts`. The advisor's ring stays on its tile, and its line sits in the tray's foot. Measured: the tray is about 64 px (one line) to 84 px (a two-line tile name); the map stays at least 65% clear at 390 and 57% at 320 while aiming (`e2e/phone-tile-aim.spec.ts`). Not built: the improvement's tile (still chosen from its card).

### City page [`citypage`]
A page for everything the tray leaves out: growth with its meter, Walls and health meters, the queue as rows with drag to reorder and × to remove, buildings, worked tiles, `Automate` as a switch. Dock: `Buy a tile`, `Add a build` (filled).

Built in `app/src/mobile/pages/CityPage.tsx` (2026-12-16, issue 2060; reworked after the UI review of PR 2061), opened by the tray's `City ›`, as a sheet of 44 px rows that may grow to 88% of the screen (80% less the advisor's line while one shows, which then stands above the page), modal over a dimmed map. Head: name, `Your capital · 3 population`, ×; the yields at reading size, each with its breakdown on a tap. Production: what it makes now with stop; the queue as rows with ↑ and × (no drag), each saying when it is done (`Done in 11 turns`, counted from now); a refused or lost build; Egypt's `Grow instead`; `Automate` as a switch row. Gold (not the Inca): a pending purchase to cancel, and `Buy a tile` with the Gold in its second line (`From 175 Gold (you have 1,226)`; to the map's priced tiles, `app/src/cityTileBuy.ts`). Then the city before the catalogue, under `Growth and defence` (no heading repeats the city's name): growth, resistance, defence (Walls, health, strength, with their rules on a tap), tiles worked, city fire, capital and goal-city lines, aircraft in its hangar, its wonders; then `Built`, its buildings as chips (an idle one says why). Then the builds by kind as rows that open their detail, each kind folded to its best three with an `All N` row; a kind with a single build joins `Other builds`, so no heading stands over one row; an older unit is listed under its line's lead once the kind is open. An improvement row says where and how many tiles it can go on (`W of Biel · 10 tiles to choose from`). A last row, `Full city sheet`, opens the older sheet for what the page does not carry yet (Raze, where to build a building, the Byzantine offer); it docks at the foot like any sheet and × or Escape puts it away, back to the page.

## 9. This turn and the Turn report

### This turn [`thisturn`]
A sheet from the turn medallion (built 2026-12-16, issue 2040: `app/src/mobile/sheets/ThisTurnSheet.tsx`). Title `Turn 203`, the year, ×. A two-way control: `4 need you`, `Last turn` (with a count of bad-news lines only; the control is hidden, and the sheet is just the need-you list under a `4 need you` heading, until a report exists; its accessible name is `Last turn's report`). Rows: the alarm first in accent, then each pending decision in the order Next visits them (one row per unit), with its unit or building painting, 3 to 6 words, a second line of place, a chevron. A row is one tap target and goes to the decision. Foot: `End turn anyway` (tap twice) and `Next: Lucerne` (filled). The two share a row while both labels fit with their padding; when they do not (320 wide, a long unit name) they stack, each full width. `End turn anyway` is as wide as its armed label from the start, so arming never moves it.

### Turn report [`report`]
The second view of the This turn sheet (changed 2026-12-16, issue 2040: a full page for a quiet turn's one line was the lowest density possible, and the maintainer's note on the old drawer asked for density). The sheet grows to 86% of the screen for it and sizes to its content. A turn stepper under the two-way control. Sections `War`, `Empire`, `World`, each a list of rows: emblem, the line's first sentence with each health change coloured from the viewer's side (the rest opens under the row), a second line saying where and `Show on map`. A row with a place goes to it on the map and closes the sheet. Your team's news shows first; `N more from other empires` adds the rest. Movement lines stay out.

## 10. Research [`research`]

A page. Nav: `Research`, and at the right `50 a turn · 29 of 50`.
- **Era scrubber**: nine roman numerals in a row; known eras in ink, the current era underlined in a thick gilt bar, the era in view in a thin ink one. Tap to jump.
- **Now researching**: a card with the painting, name, Science meter, turns and finish turn (no order badge: `Researching now` says it is first).
- **Era sections**: `VI · Machine Age  1 of 6 known`. Each technology is a card with a 44 px painting, its name, cost, and the headline unlock. States read without a tap: available is raised paper with a `+`; queued shows its place in a badge where the `+` was; researched is a sunk one-line 44 px row with a green edge and a check; locked is dashed and says what it needs (each name an inline link).
- **Tap a card**: it opens in place; its header keeps only the name, and it lists every benefit with its painting (a benefit opens a slip, above the row, only when the slip says more than the row). Opening a card changes nothing: inspecting is never committing, the same rule as Build detail. The open card carries the buttons. Not queued: `Research` (the one filled button while the card is open, the dock's `Done` stepping back to quiet; replaces what is being researched and keeps the rest of the queue behind it) and `+ Queue` (adds it at the end). A far technology's forecast counts the route in the same line (`1390 · turn 422, counting the 12 it needs`) and adds the route only when a button is pressed; a cost and a count of turns side by side always describe the one technology. Already queued: `Research first` and `Remove`.
- **Free technologies** (`ChooseFreeTechs`, a decision the turn waits for): the medallion's badge becomes a gilt `Free` and the Next plaque stops on it. The page opens with a banner under the nav (`Choose 2 free technologies`), the cards that can be taken are raised and ringed, and tapping one opens it with `Take free` as the filled button. The dock counts `1 of 2 chosen` and its `Done` is filled only when all are chosen.
- **Treatise pause** (`treatisePause`): while a treatise is being written and Science is paused, the medallion's ring is grey with a pause mark and its badge shows the turns until research resumes. On the page, Now researching reads `Paused · resumes turn 121` with the reason in one line, and `50 a turn` in the nav is struck through.
- **Dock**: `2 queued / Electricity, Assembly Line` and `Done`; `Nothing queued` alone when empty (the now card says what to do), `Every technology is known` once the catalog is done. One filled button per state: Done is filled once anything is queued (or every technology is known), unless an open card offers Research; while the advisor rings a button on the open card, Research steps back to paper too, since the ring is the call.

No sideways tree on a phone. Prerequisites are named on the locked card and tapping the name scrolls to it.

Built in `app/src/mobile/pages/research/ResearchPage.tsx` (2026-12-16, issue 2082), opened by everything that sets `techOpen` (the research medallion, This turn's research row, Next: Research, the menu's Research row); the desktop research screen is not mounted in the shell. The card states, the queue edits and the dock's lines come from `pages/research/researchCards.ts` over the shared `ui/eraResearch.ts`; the card wording (`techCardLine`, `benefitLine`) moved to `ui/techCardUnlocks.ts`, shared with the desktop tree. The now card sits above the era of the technology being researched (your era when nothing is queued), and the page opens on it: the engine's era is the first with an unknown technology, so an old Ancient technology left unresearched (the turn-203 save's Sailing) keeps your era at I while the research is in era VI. While an unqueued card is open its `Research` is the one filled button and Done steps back to paper; otherwise Done is filled once anything is queued. The Treatise pause greys the research medallion's ring and its badge shows a pause mark and the turns left. Not built here: the free-technology choice still opens the older picker (its banner, raised cards and `Take free` are left to a follow-up).

## 11. Victory race, Score ledger, Diplomacy

One page with a three-way control: Race, Score ledger, Quick deals.

Built in `app/src/mobile/pages/race/` (2026-12-16, issue 2083): `RacePage.tsx` (the three views; rows and sections from `raceRows.ts`), `EmpirePage.tsx`, `OfferSheet.tsx`, `DealPage.tsx` and `WarPeacePlate.tsx`, mounted by `RaceLayer.tsx` in the shell for `vpExpanded` (the race pill), `diplomacyOpen` (an empire's row, a city card, This turn), `diplomacyTakeover` (a deal, a declaration) and `warPrompt` (the coalition button, an attack at Peace); a met empire opens its page over the race, so back returns there. Logic the desktop panels held moved to shared pure modules: `raceView.ts` (row relation, hold words, ledger lines, team figures), `diplomacyTerms.ts` (offer and relation wording, answering), `dealDraft.ts` (the deal being drafted, its live answer and forecasts), `warPlate.ts` (what a declaration does, army points), `warPrompt.ts` (the coalition move), `deals.ts::giftForecast`. Quick deals shows only when the game has deals. Declare War sits last on the empire page below a rule rather than in its dock: three buttons do not fit 320 px, and the leader-screen rule puts it last. Peace talks are built on the same plate (`PeaceTalksPlate`, opened once per offer by the shared `usePeaceOffer.ts`), so the shell no longer mounts the desktop peace talks. Not built yet: the goal controls on your row, and a war declared on you as the plate (the turn's story still announces it with its alarm screen, which increment 7 rebuilds).

### Race [`race`]
One 62 px row per team, ranked: portrait, name, relation badge right after the name, pip track in the empire's colour (yours gilt), VP as a 30 px numeral, chevron. A holder's row replaces its pips with `Holding 10 VP · wins in 6 turns` in accent. Unmet empires fold into one `?` row. The dock holds the one action the race calls for, when there is one (`Stop Sparta: join the coalition`). A row opens the empire's page.

**Age cards you have not paid.** `Not now` on a New Age card (section 12) only closes the moment. While the card can still be paid, your row on the Race page has a second line, `Age card: 120 Gold for +1 VP`, with a `Pay` button that reopens the same New Age plate. The race pill carries the accent needs-attention dot when the desktop chip would count that card: it scores this turn and paying is not risky now (`pointsAvailable.ts`, issue 2147). It also stays in This turn as a quiet row (End turn asks once, "End turn with VP unclaimed?", with Pay as its primary, for each new set of unclaimed points, issue 2107).

**Faction goals you can act on.** Your row's goal line is a control when the goal has an action: Egypt's Royal Tomb shows its meter with `Pause` or `Resume`; Rome's Colonia shows `Show sites`; Sparta's shows `Retire this veteran` on a unit that qualifies. The same action is on the goal's own readout on the supply rail (tap the tomb coin), so it is one tap from the map.

### Quick deals
A list for acting on several empires at once. One section per agreement the game offers (Peace, Open Borders, Alliance and any a faction adds), and under each a row per met empire that would agree now: portrait, name, relation badge, and the price from your side (`−80` red, `+40` green, `Free`). A row opens the Deal table filled in with that deal; nothing is offered from the list itself. Empires that would refuse are folded into one line per section (`3 would refuse`), which opens them with `What would it take?`. An offer waiting for your answer is the first row of the page.

### Score ledger [`ledger`]
One empire per screen, yours first, swiped sideways, with a portrait strip as the index. Four rows per empire: Ages, World wonder, Rival capitals, the faction goal; each with its painting or icon, what was scored, how it can be lost, and `+N`. A goal in progress shows its meter. No table.

### Empire page [`empire`]
The leader screen. The people's painting across the top 30% fading into paper; name, rank, pips, relation badge. A row of four figures (Gold, army points, cities, Science). A pending offer is a bordered row with `Answer`. Then `Germany would agree to`: one row per agreement with its price from your side (`−80` red, `+40` green), each opening the deal table filled in. Dock: `Give Gold` and `Make a deal` (filled when no offer waits). `Declare War` (quiet, accent text) is not in the dock: it sits last in the page body below a rule (decided 2026-12-16, issue 2083; three dock buttons crowd 320 px), and opens the war plate.

### Deal table [`deal`]
A page. Agreement chips across the top. `You give` and `Germany gives` stacked, each a list of term rows with × and `+` chips to add terms. Gold has one stepper. Above the button a live answer: `Germany will accept. You pay 80 Gold when they accept, then 4 a turn.` `What would it take?` fills in their price. `Offer deal` is the filled button.

### Proposal received [`offer`]
A sheet over the dimmed map: both portraits overlapping its top edge with the treaty emblem between them, the offer as a serif headline, the treaty's two-sentence definition, cost and timing, then `Decline`, `Counter`, `Accept` (filled).

### War and peace [`war`]
Full-screen moments. Declaring War: the rival's painting, `Declare War on Germany?`, the consequences as icon rows (army points both sides, who leaves or joins, Gold lost), `Keep the Peace` first with focus and `Declare War` as the one filled button, in red. Peace talks and war declared on you use the same plate.

## 12. Moments

- **Wonder reveal** [`wonder`]: the painting on the top two thirds, a kicker with the city and the VP, the name, three lines of history with `Read more`, `Continue` in thumb reach. The film plays first, letterboxed, as today.
- **New Age and score check** [`age`]: the Age painting, the Age's name, your VP as the target's boxes (kept, then held with a second mark, then the new card outlined), a line on where you stand, the Age card as one row (name, ask, VP), then `Not now` and `Pay the price` when the card can be paid now (it opens the Pay plate), else `Continue` alone. An older card whose price rose shows the old price crossed out on one line. The boxes stamp in on opening; the advisor's `How to win` note replaces the win line on the first two checks.
- **First contact, unit introductions, naming**: the same shape. Painting, kicker, title, at most three lines, one filled button at the foot.
- **Built in `app/src/mobile/moments/`** (2026-12-16, issue 2084): `PhoneMoment.tsx` draws the held wonder, natural wonder, era-up, score check, first contact, unit introduction and naming cards as plates (`Plate.tsx`: the painting on the upper 60%, faded into the paper; the words bottom-anchored; one filled button, quiet links beside it). The moment lane (`celebrate/MomentLane.tsx`) keeps the queue, the timing and the keys and hands the plate its card (`plateText.ts::phoneDraws`); what the buttons do is `celebrate/momentActions.ts`, shared with the desktop takeovers. First contact is their leader's portrait over the era painting, the greeting, one strength and one weakness in the third person, and where they are, with `Diplomacy` quiet and `Continue` showing the place; the era-up names three new pieces and counts the rest; naming renames in place and `Continue` selects the unit. A natural wonder another empire already claimed also closes on a tap on its painting, swallowed; every other plate closes only through its own buttons. Films play first through the shared player; none under reduced motion or with Map animations off, and a plate shows only once its pictures have decoded (at most 600 ms). The timed cards (treaties, cities, techs), the tech unlock card, the VP takeover and the raid film are still the lane's own on a phone.

### Watching a game [not in the prototype]
Observer games (AI against AI) and an eliminated player watching on use the same shell with the command cluster replaced by a **playback bar**, one floating capsule at the foot, 52 px: step back, Play or Pause (filled, the one primary), step forward, speed (`1×`, a tap cycles the speeds), and the perspective as a portrait (tap for a sheet: every empire, and `Everything`). The turn medallion stays at its left with no badge. Trays are read-only: stats and orders show, orbs do not. The top row keeps the race pill and Menu; Treasury and Research show the watched empire's. This is built in increment 4 with the command cluster's other states, so the old observer bar's phone CSS is replaced before increment 9 deletes it.

## 13. Menu and Settings

- **Menu** [`menu`]: a sheet. Head: your portrait, people, turn, year, autosave state. Rows at 52 px: Settings, How to Play, Cities, Load an earlier turn, Save to file, Exit to title. Built in `app/src/mobile/sheets/MenuSheet.tsx` (rows chosen by `sheets/menuRows.ts`, by the desktop menu's rules): Account or Sign in sits under Settings when accounts exist; Load from file and Export game history sit under a quiet More row; an online game ends on Leave the game, or for its host on End the game for everyone (a second tap ends it), with the hosted game's Save to file and its listed name. The menu may grow to 88% of the screen (`.m-sheet.m-menu-sheet`, one cap at every size, with More open or shut), over the kit's 70%: it is modal and the map is not in use behind it. Cities opens the phone Cities and Army list (below).
- **Cities and Army list**: built in `app/src/mobile/pages/EmpireListPage.tsx` (2026-12-16, issue 2111), a sheet (88% cap, like the menu) the menu's Cities row opens through the store's `citiesOpen`, so the desktop table never mounts in the shell. Its head is the two-way control, `Cities 6` and `Army 23`, and ×; under it how many cities need you (`2 need you`: exactly the rows drawn red, idle, stalled, with no output or waiting on something only you can fix; idle units on Army), with no total since the switch already counts them, and one quiet sort control (a sort glyph, not a menu chevron) at the right that steps to the next order on each tap (Production, Population, Food, Gold, Science, Strength, Needs you (the red rows first, then the soonest done), Name; Gold is left out for the Inca; the choice is kept per browser). There are no checkboxes, no select box, no tracked capitals, no table and no bulk Automate (Automate is on each city's page). A city is one 52 px row: what it builds as its picture (a red alert emblem when idle), its name with the capital star, what it makes and the turns on the right, then its numbers as icons (population, Food after eating, Production, Gold, Science, strength), the sorted one in ink. A unit is the same row: its picture, its name (and a veteran's own), its health, and its status and place (`Fortified · In Bern`), sorted by Needs you, Health, Era or Name. The numbers are the desktop overview's (`citiesOverview.ts`), the unit status words the Army overview's (`armyStatus.ts`), and the sorts `pages/empireLists.ts`. A tap on a row puts the sheet away and selects that city or unit on the map; upgrades stay on each unit's tray and page. Not built: upgrade actions in the list.
- **Settings** [`settings`]: a page of grouped rows with crafted switches and sliders. Sound (switch, Effects, Music), Play (Advisor, Show every step again, Map animations, Vibration), Account (Sign in). The version line is at the foot.
- **How to Play**: a page with a contents list; each chapter is a page. Deep links from slips open the chapter.

Built in `app/src/mobile/pages/SettingsPage.tsx` and `pages/GuidePage.tsx` (2026-12-16, issue 2085) on the kit's `Page` (`kit/Page.tsx`: a 52 px nav row with a back chevron, a scrolling body, a dock; over a game a modal `<dialog>`, so Escape goes back), with `SwitchRow` and `SliderRow` (a `role=switch` row, a styled range). Settings also keeps Offer campaigns, and Full screen and Install on the web (not in the app); Account shows only where accounts exist. The title's gear and the Menu's Settings row open the same page. How to Play renders the Guide's own sections (`ui/GuideContent.tsx`, unchanged): contents as numbered rows, one chapter per page with `Next chapter` at its foot; the Guide's deep links (`useGuide.show(section)`) open the chapter, and Back from it returns where the link was.

## 14. Before the map

- **Title** [`title`]: as built on 2026-12-11, with `Continue` as the filled button when a game exists, `New game`, `Multiplayer`, `How to Play` as serif rows, and Settings as the corner medallion. Sign-in moves into Settings.
- **Single Player setup** [`setup`]: one screen, no scroll. Your people is the painting across the top with `Change`. Opponents are a row of medallions under a stepper; tap one to pick a people or a team. AI level and map size are three-way controls. `Start game` in the dock.
- **Faction picker** [`picker`]: a pager. The painting is the page; swipe for the next people; a portrait strip is the index. Name, motto, two strengths, one price, the goal, each one line with an icon, then `Play as Switzerland`. `Full rules` is a link under the goal.
- **Multiplayer** [`mp`]: joinable games as rows with `Join`, a private code field, `Host a game` in the dock.
- **Game room** [`room`]: the invite band (code, `Copy invite link`), seats as rows with a ready check, the settings in one line, `Ready` or `Start` in the dock.

Built in `app/src/mobile/pregame/` (2026-12-16, issue 2085), chosen in `App.tsx` when the phone shell is on (`mobileShellOn()`: the app, or `?mobile=1` on the web); the web without it keeps the old phone screens. The title keeps its painting and its rows in today's order (`New game`, `Multiplayer`, a quiet `Load game`, `How to Play` (the rulebook's name, in title case); a Continue with no saved game at all is left out) and has no account button (sign-in is in Settings). `SoloSetup.tsx`: the hero painting with `Change`; the − N + stepper and medallions; Teams behind a switch, which puts a team chip on every empire (a chip opens `TeamSheet.tsx`); AI level and map as three-way controls, each with a one-line sub (Training keeps its full warning); Watch and the map seed under More options; `Start game` in the dock, `Tap again to replace` when a saved game would be lost. It fits 390×664 without scrolling; at 320×568 the body scrolls under the dock. `FactionPager.tsx`: swipe or tap the strip (seven portraits, five at 320 px); swiping only looks (the painting slides in from that side), the button chooses; rule lines are shown whole and scroll if they must, while the strip and the button never scroll away; `Full rules in How to Play` opens the peoples' chapter and Back returns to the pager. `MultiplayerHome.tsx`: open games as rows (the first joinable `Join` is the filled button; then `Host a game` is quiet), loading, empty, offline and error states, the private code and your name in 16 px fields, Host a saved game. `GameRoom.tsx`: the host's room (invite band once online: the private code if the game has one, then `Copy invite link`, which fills the band when there is no code; seats as rows opening a seat sheet, Add an AI empire, the settings line opening a sheet, `Host the game` in the dock until the room is online, then `Start game`, as on desktop) and a guest's (Take seat, Change your people, your name, `Ready` then a quiet `Ready ✓`, Leave seat). One seat reads the same in both views: an online seat nobody holds is `Open seat` with a dashed portrait. A full game in the Multiplayer list has no Join. The lobby's draft, rules and Start are the desktop lobby's (`app/src/lobbyFlow.ts`, `lobby.ts`, `lobbySeats.ts`, `net/openGames.ts`).

## 15. End of game

- **Victory** [`victory`]: painting, turn and year, `Victory`, the reason in one sentence, a podium of three portraits with VP, `Game report` (filled), `Back to title`.
- **Defeat** [`defeat`]: the same plate greyed, the winner as the title (`Celts win`), the reason, where you finished (`You finished 2nd, 1 VP short.`), and the same buttons. A `Next time` line from the post-game coach waits for the coach to exist in the game. An empire that falls while the game goes on gets the plate with `Watch the rest of the game` as its one filled button.
- **Game report**: a page per section (Summary, Over time, Battles), each chart one measure at a time, full width.
- **Built in `app/src/mobile/moments/`** (2026-12-16, issue 2084): `EndGamePlate.tsx` (the film first, then the plate; `Game report` filled, `View the map`, `One more turn` where offered and `Back to title` as quiet links) in place of `GameOver` in the phone shell, with its words from `app/src/gameOutcome.ts`, shared with the desktop reveal. `GameReportPage.tsx` is a page with a three-way control (`Summary`, `Over time`, `Battles`): the final standings and your story; one measure at a time, picked from one row of icons, as a full-width chart with the empires' final values under it (tap one to pick out its line); each empire's wars and cities taken and lost, then the wars and captures in order. Its dock is `View the map` and `Back to title` (filled; `Leave game` online, as on the plate); the back chevron returns to the plate. The turn is said once, on the plate.

## 16. Component architecture

```
app/src/mobile/
  MobileGame.tsx        root: <MapCanvas presentation="touch"/> + Hud + BottomSurface + overlay stack
  shell/
    Hud.tsx             TreasuryPlaque, RacePill, ResearchMedallion, MenuMedallion, SupplyRail, AlarmChip
    BottomSurface.tsx   one child at a time: command | unit | air | city | build | aim | forecast | promote
    CommandCluster.tsx  TurnMedallion + NextPlaque (armed end-turn state)
    MapTools.tsx
    Toast.tsx
    overlays.ts         a stack of at most one sheet and any number of pages
  trays/    UnitTray, AirTray, PromotionTray, CityTray, BuildDetail, AimStrip, ForecastStrip
  sheets/   ThisTurnSheet, MenuSheet, OfferSheet, TargetListSheet, TeamSheet
  pages/    TurnReportPage, ResearchPage, RacePage (Race, Ledger, QuickDeals), EmpirePage, DealPage,
            CityPage, UnitPage, BreakdownPage, SettingsPage, GuidePage, GameReportPage
  moments/  RevealPlate (wonder, age, first contact, unit intro), WarPeacePlate, EndGamePlate
  pregame/  Title, SoloSetup, FactionPager, MultiplayerHome, GameRoom
  kit/      Plaque, Medallion, Coin, Orb, Tray, Sheet, Page, Slip, Toast, Stat, Meter, Segmented,
            Switch, Slider, Row, mobile.css (tokens.css values only)
```

**What is shared, and only this:** the store and selectors, `orders`, the WASM engine, `map/` (renderer, hit testing, camera), `brand/tokens.css`, art assets, and pure view-model modules with no JSX: `advisorModel`, `advisorTips`, `vpModel`, `forecast` logic, `airWing`, `siege`, `empires`, `buildLabel`, `data`. Where the logic a tray needs lives inside a desktop `.tsx` today (`UnitPanel.tsx::unitLead`, `CityPanel.tsx::appendAll`, `EndTurnConfirmation.tsx::phoneDecisionLabel`, the forecast headline in `ForecastCard.tsx`), it is first moved to a pure module that both sides import. The mobile layer never imports the desktop component to get at it.

**The switch is one branch at the root.** `App.tsx` chooses `MobileGame` or the desktop `Game` from `usePhoneLayout()`. No other component asks.

**The boundary is enforced, not agreed:**
- an ESLint `no-restricted-imports` rule: files under `app/src/mobile/` may import from `mobile/`, `brand/`, `map/`, the store, `orders`, assets and the listed pure modules; never from `ui/*.tsx`, `screens/`, `celebrate/*.tsx` or any `.css` outside `mobile/` and `brand/`;
- a unit test, `app/src/mobile/boundary.test.ts`: the count of phone media-query blocks, `max-width: 699px` and `max-width: 700px` counted together (73 today: 65 and 8) and of components calling `usePhoneLayout()` (35 today) may only go down, and reaches 0 and 1 at the end;
- `mobile.css` uses no `@media` width queries at all; the 320 floor is handled with container queries on the root.

## 17. Proof

- `e2e/mobile/clear-map.spec.ts` asserts the floors in section 4 at 390×664 by rasterising the bounding boxes of every element with `data-chrome`, the way the prototype measures itself.
- `e2e/mobile/turn-one.spec.ts` plays turn 1 by following the toast and the ring, checking with `elementFromPoint` that each target is uncovered before the tap.
- One tour spec per screen in `e2e/tour/mobile/`, at both sizes, with the longest label and a two-human seat.
- Every state asserts at most one filled action (a selected segment of a control is not an action).

## 18. Decisions (settled 2026-12-15, as proposed)

1. **Science per turn leaves the map screen** (it moves to the research slip and page). The top row does not fit otherwise at 390 without shrinking the race pill.
2. **The people introduction is cut on phones.** The picker is the introduction.
3. **Research on a phone is a list by era, tap to open, not a tree.** Queuing takes two taps, not one.
4. **The Score ledger is one empire per screen**, not a comparison table.
5. **Sign-in moves from the title into Settings.**
6. **`legatum-ui` phone section**: the "turn dock 54 px bar" and "top bar 44 px" rules are replaced by sections 4 and 5 once this is approved.
