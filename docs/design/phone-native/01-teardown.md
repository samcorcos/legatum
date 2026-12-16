# Phone teardown: what says "adapted web app" on every screen

Date: 2026-12-15. Issue 2008. Judged at 390×664 from the live build (`legatum-shots/`, including `verify-1991-1992/`, `final-live/`, `deep-phone/`, `midlate-audit/`) against the hands-on Tacticus study (`t001`–`t373`).

## The cause, in numbers

The phone game is the desktop game with overrides. The code says so:

| Measure | Count |
| --- | --- |
| Phone media-query blocks (`max-width: 699px`: 65 in 21 files; `max-width: 700px`: 8 in 6 more) | 73, in 27 CSS files |
| `phone*.css` override files | 11 files, 2,588 lines |
| Components that branch on `usePhoneLayout()` | 35 |
| Components built only for the phone game screen | 3 (`PhoneSheet`, `PhoneNextBuild`, `PhoneSoloSeats`) |

Every in-game phone surface is a desktop component (`TopBar`, `SeatBar`, `UnitPanel`, `CityPanel`, `ForecastCard`, `TechTree`, `ScoreLedger`, `DiplomacyPanel`, `PromotionModal`, `TurnReport`) re-flowed by CSS. Ten merged fixes (PRs 1906 to 1992) each shaved one of them. None changed what they are. That is why the screen still reads as a web page: the parts are web-page parts.

## Seven tells that repeat on every screen

1. **Bars.** Full-width strips stacked from the top (top bar 44 px, resource strip 40 px, advisor card 100 to 200 px) and from the bottom (sheet, then dock). A native game floats instruments on the map.
2. **Boxes.** Square 1 px bordered rectangles with prose inside, sitting over the map: advisor card, move card, promotion modal, forecast card. A native game puts the number on the hex.
3. **Two bottom surfaces.** A selection sheet stacked on the turn dock, in every selection shot. Together they take 150 to 330 px.
4. **Drawer chrome.** A grey drag handle, a brass top border and a × row above the content: 36 px of chrome that says "web bottom sheet".
5. **Words where a picture should be.** Three text buttons in a row (`Auto-explore`, `Sleep`, `Skip this turn`), a unit named in 14 px text with no unit in sight, an empire's score as a form of labelled rows.
6. **Forms and tables.** Tracked-caps field labels (`FACTION GOAL`, `WORLD WONDER`), key/value rows, a `Close` text link top right, disclosure triangles (`▸ Tile details`, `▸ Advanced`).
7. **Confirm cards.** A card with a sentence, a full-width button and a second sentence telling you that you could have tapped the map instead.

## Screen by screen

Clear map is the share of the 390×664 screen with no chrome over it, estimated from the shots by adding up the bars and sheets.

### Title (`l01-title.png`)
The best phone screen in the game, and the only one designed for a phone. What still reads as web: the `Sign in` pill in the top corner (an account button is a website's first concern, not a game's), and `Load Game…` with an ellipsis, a desktop menu convention. No Continue in the shot, so the primary sends a returning player to setup.

### Single Player setup (`l02-setup.png`)
A settings form. A header rule, a `You play` label, one boxed card, then a list of five identical `Random people` rows, each with a `?`, a chevron and a ×, scrolling under a docked button. Five rows that say the same thing are a table. The map size and AI level are below the fold. The faction art, the game's best asset, is a 60 px circle.

### People introduction (`l04-people-intro.png`, `final-390-01-opening.png`)
A wall. Three bordered paper cards with tracked-caps red headings (`YOUR STRENGTHS`, `WHAT IT COSTS YOU`, `YOUR GOAL`) stacked over a darkened painting, cut off mid-card by a footer holding a brass gradient `Begin` button, the one brass button left in the game. It repeats the faction sheet the player read a tap earlier. Tacticus puts the player on a hex inside ten seconds.

### Faction picker
Not in the shot set at 390. As built (`phoneSetup.css`) it is a portrait strip over a sheet of prose with ratings. It is the right idea held back by the sheet: the painting is a header, the text is the screen.

### Multiplayer and game room
Not in the shot set. As built these are the desktop doors and seat table restyled by `phonePregame.css`: two framed cards, form fields and a table turned into two-line rows.

### Top HUD (`live-390-01-topbar-pill.png`)
A five-cell table: Gold, Science, Research, VP pill, Turn, Menu, separated by vertical rules, with a teal rule under it. It is a website nav bar. The `Research / Electricity` cell is two lines of text with a progress underline; the hamburger is a bordered square. 44 px tall and the full width, so the map starts 44 px down on every screen.

### Strategic resources (same shot)
A second full-width bar, 40 px, holding three chips at its left end and 60% empty paper. A row that exists to hold three coins.

### Victory race and active hold (`measure-1902-*`, `t203-race-01-map.png`)
Before PR 1991 a third bar (`You □□□□□□□□□□ Lead □□□□□□□□□□ ▾`). Now a pill inside the top bar, which is right, but boxed inside a table cell with a double border. A rival's hold has no presence on the map screen beyond the pill's text.

### Advisor (`live-390-01-topbar-pill.png`, `t203-390-01-this-turn.png`)
A bordered card with a brass top edge, a bell, a serif title, a paragraph, a bold instruction and a `Not now` link: 110 to 200 px of prose over the top third of the map. In `t203-390-01-this-turn.png` it stacks with the VP strip and a sheet, and the map is a 70 px slot. In Research (`deep-phone/t203-390-05-research.png`) it is a second footer under the footer.

### Map tools (`live-390-01-topbar-pill.png`)
`Lens: Default` is a square text button with a 1 px border, bottom left. `Map` is a square icon button, bottom right. Two different shapes for one family, both web buttons.

### Turn dock (every shot)
A full-width 60 px paper bar with two rounded buttons, `This turn` and `Next: Unit`, the second ringed in brass. It is the page footer. It stays on screen under every sheet.

**Map, your turn: about 62% clear in the live shot.** Target 70%.

### Unit selection (`l13-unit-peek-sheet.png`, `war-02-ranged-selected.png`)
Dock, plus a sheet with a drag handle, a × row, the word `Scout` in 14 px serif, a health line with no number, and three equal text buttons. No picture of the unit. `Auto-explore` is filled ink while the advisor asks for a map tap: two primaries. With the advisor and VP strip this state shows about 45% map.

### Move preview (`verify-1905-preview-390x664.png`)
The tell in one screen. After a tap on a tile, a 270 px card rises: a bold title, `Close`, a sentence (`1 turn path. Orders resolve when everyone is ready.`), a full-width `Confirm move` button, a line saying `Or tap this tile again to confirm.`, and a `▸ TILE DETAILS` disclosure. The map mark that does the same job is already there, half hidden behind the card. Tacticus: footprints and a ✓ on the hex, no card (`t037`).

### Ranged, siege and the combat forecast (`war-02-ranged-selected.png`, `e2e/phone-targeting`)
The forecast is the desktop `ForecastCard` in a sheet: a strength table and notes. No damage is drawn on the map; the player taps enemies one at a time to learn what a shot would do. Tacticus prints the damage on every legal target the moment the unit is selected (`t019`, `t131`).

### Air wing (`verify-1953-1954/1953-390-01-fighter-peek.png`, `…-03-strike-targeting.png`)
A full-width `Strike…` button over three more `…` buttons. An ellipsis on a button is a desktop menu idiom. Targeting shows an italic red sentence, `Tap a target on the map, or pull up for the list.`, an underlined `Cancel` link, and no marks on the targets. Four stacked surfaces in that shot: top bar, resources, VP strip, advisor, then sheet and dock. About 33% map.

### City selection (`war-04-city-midgame.png`)
The desktop city panel in a drawer: a yields row with vertical rules, a growth line, a `▸ Tiles 10 worked · 10 owned` disclosure, `Now producing`, a red warning sentence, `Queue  Empty · add from the list below`, and the build list starts below the fold. About 15% map when open.

### Build tray and detail (`verify-1991-1992/live-390-02-build-tray.png`, `…-03-build-detail.png`)
The newest work and the closest to right: art cards over the map. Still web: it sits on top of the dock (double bottom), an `All builds & Buy ↗` link with an external-link arrow, a stray × beside the current build, and cards that put a class label in brackets under the name. The detail is a bordered card inside the sheet with a split `+ Queue | Buy 85` table row and a `More` link. City selected with the advisor up: about 30% clear. Target 50%.

### This turn (`t203-390-01-this-turn.png`, `l24-end-turn-anyway-modal.png`)
A drawer of text rows: a red `4 still need you` line, sentences of 15 to 20 words wrapping to three lines, a chevron. No unit or city art on any row. `End turn anyway` floats in the middle. The end-turn confirmation is a second sheet with a bulleted HTML list (`• Scout near Rome`) and two stacked full-width buttons.

### Turn report
Not in the 390 shot set. As built (`TurnReport.tsx` with `phoneViews.css`) it is the desktop report list inside a full-screen dialog with a text stepper.

### Research (`deep-phone/t203-390-05-research.png`)
A long page of bordered boxes. A stats sentence under the title, a right-aligned `Your era` label, era headings with a "Needs all Renaissance" sub-line, then cards with solid and dashed borders and a square `+` button. A footer bar holds `Researching now · 1`, a `Details ⌃` disclosure and a square `Done`. The technology art is 20 px. Nothing shows where you are in nine eras.

### Score ledger (`mid-03-vp-race.png`, `deep-phone/t203-390-03-score-diplomacy.png`)
A form. A red tracked kicker `+ VICTORY POINTS`, a two-line rules paragraph, a `Close` text link, then one bordered card per empire holding tracked-caps field labels and values, a full-width `Diplomacy · War` button, and `▸` disclosures under `How to score`. Seeing three empires takes about four screens of scrolling.

### Diplomacy (`deep-phone/t203-390-04-diplomacy-panel.png`)
A desktop page in a column. A 110 px framed portrait pinned top left with empty paper beside it, the name below it, an italic motto, a location line with an underlined link, a row of three small marks, then paragraphs of rules text (`War: You can attack each other, and so can the allies who joined each side…`). No action is visible without scrolling. The tab control is the only native element.

### Promotions (`t117-01-promo-modal.png`)
A centred web modal: double gilt border, tracked-caps kicker `VETERAN PROMOTION · TIER 1`, two tan boxes, a `Later` text button, over a dimmed map and a dimmed sheet whose buttons show through. The unit being promoted is hidden behind it.

### Age and wonder reveals, score check
Not in the 390 shot set. As built (`celebrate/`, `eraTakeover.css`) the films letterbox correctly, but the cards after them are the desktop cards scaled down, with Continue at the bottom of a centred plate.

### Game menu (`war-04-menu.png`)
A dropdown: a bordered rectangle hanging from the hamburger at the top of the screen, as far from the thumb as possible, with `Save to file…`, `Load from file…` and a `▸ Advanced` disclosure. In the same shot an error toast prints a raw `TypeError` over the unit sheet.

### Settings
As built: a bottom sheet of the desktop dialog's rows with the browser's own checkboxes, sliders and selects (the `legatum-ui` skill lists crafted controls as "not done yet").

### Victory and defeat
Not in the shot set. As built (`GameOver.tsx`, `PostGameReport.tsx`) the reveal is the desktop plate; the report's chart and tables are desktop tables.

## What Tacticus does that Legatum does not

| Tacticus (shot) | Legatum today |
| --- | --- |
| No bars in battle: a thin unit strip, two action orbs, one end-turn orb (`t038`, `t019`) | Up to four bars and two bottom surfaces |
| Damage printed on every legal target at selection (`t019`, `t131`) | Tap each enemy, read a card |
| ✓ on the hex, tap again to commit (`t037`) | A confirm card with a button |
| End turn: tap twice on the orb (`t032`, `t186`) | A modal with a bulleted list |
| One 8-word instruction with an on-map pointer (`t007`) | A titled prose card |
| Ready units bright, acted units grey (`t038`) | Open This turn to find out |
| Any icon explains itself on tap (`t057`) | Sentences inside the cards |
| Character sheet fits one screen, art first (`t067`) | Empire and city pages scroll, text first |

## What stays

The painted map, banners and unit miniatures already look like a game: with the chrome hidden, the capture in `prototype/maps/` is the best screen Legatum has. The title screen's voice (painting edge to edge, one ink primary, serif rows) is right and becomes the voice of every full screen. The rules content is sound: forecast wording, the single-primary rule, `Tap` copy, tap-again confirmation and the race pill all carry over. The redesign changes the container, not the facts.
