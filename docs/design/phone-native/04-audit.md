# Phone audit: what still reads as desktop

Date: 2026-12-16. Issues 2016 and 2040. Method: a scripted tour of the phone shell (then behind a flag, the shell the iPhone app runs) at 390×664 and 320×568 with touch, on a new game (seed 424242, turns 1 and 2) and on the checked-in saves `p892-race-panel-t203` (eight empires, Lucerne under attack), `sidebar-mid-t117` and `p892-fighter-t204-1432`. Every surface a player can reach from the map was opened and photographed; the findings below are from those screenshots, judged against `02-spec.md` and the maintainer's 2026-12-16 note on the This turn drawer:

> "this drawer that pops up on the bottom of the screen still very much feels like it was adapted from desktop. The information density is very low. I almost feel like I would never look at this on a mobile device. It's not really clear what it's telling me right now."

The same note called the increment 1 shell "a huge improvement". The map screen, the floating top row and the unit tray are not in question; everything below them still is.

## The pattern

Each finding is one of five failures. Naming them makes the fix the same everywhere:

1. **Control before content.** The first thing in a sheet is a back label, a turn stepper with empty arrow boxes, a filter toggle or a heading that repeats the title. The news is below the fold, or one line.
2. **Prose where a row belongs.** "Lucerne is under attack: ranged attacks alone can't take it. It falls in about 4 turns if the enemy unit nearby joins" is a desktop sentence. A phone row is a picture, three to six words with the subject in bold, and a second line saying where.
3. **A tall surface for little content.** A sheet sized to the screen, not to what is in it: the turn report for a quiet turn is a drawer with "Nothing happened on turn 1." in it.
4. **A desktop panel in a phone frame.** Tracked capitals (`VICTORY POINTS`, `NEEDS YOUR DECISION`, `EMPIRES`), boxed `<dialog>`s with a Close word in the corner, select boxes, checkboxes, stat grids of label-over-number.
5. **Two surfaces, or the wrong one.** A modal over a sheet, a popover menu anchored to a medallion, a review dialog for a decision the sheet could take with a second tap.

## Screen by screen

Severity: **blocker** (the user would stop using it), **major** (reads as desktop), **minor**. The increment is the one in `03-plan.md` that replaces it.

| Screen | What the shot shows | Failures | Severity | Increment |
| --- | --- | --- | --- | --- |
| This turn (turn medallion) | Centred `This turn` title under a grey drag handle, a red `4 still need you` label, rows of prose ("Promote Field Cannon: choose a veteran specialization", "Bern can't start its Castle: choose another build"), no pictures, the list cut by the foot, `End turn anyway` alone at the foot and no primary | 1, 2, 3 | blocker | 4 (issue 2040) |
| Turn report (inside This turn) | `‹ This Turn` back row, a stepper with empty arrow boxes, `LATEST` kicker, `Filter Everyone ⌄`, then one italic line, "Nothing happened on turn 1." | 1, 3 | blocker | 4 (issue 2040) |
| End turn review | Boxed sheet titled "End turn with decisions pending?", a sentence, a bullet list repeating This turn's rows, two full-width buttons | 2, 5 | major | 4 (issue 2040): ending early is a second tap in This turn |
| Menu (menu medallion) | Desktop popover anchored under the medallion: `Save to file…`, `Load from file…`, `Settings`, `How to Play`, `Exit to title`, `Autosaved each turn`, a `▶ Advanced` disclosure; the city sheet stays open beside it | 4, 5 | major | 4 (menu sheet) |
| Settings | Desktop dialog: `Close` word, On/Off two-box toggles, red range sliders, `Full screen` (meaningless in the app) | 4 | major | 8 |
| How to play | Desktop guide in a dialog | 4 | major | 8 |
| Research (research medallion) | Full page, good bones (list by era, painted unlocks), but the header is three lines of numbers, a `Your era` button, `+` boxes beside cards, and a foot with `Details ^` and `Done`; the advisor line sits under the foot as a third bar | 1, 4 | major | 5 |
| Race pill → Score ledger | Desktop ledger: tracked capitals (`+ VICTORY POINTS`, `FACTION GOAL`, `WORLD WONDER`, `KEPT FOR GOOD`, `HELD`), boxed cards, a rules paragraph first, a `Close` word | 1, 4 | major | 6 |
| Diplomacy | Desktop panel: a pill segmented control, a boxed `NEEDS YOUR DECISION · No offers waiting.` banner (a box to say nothing), `EMPIRES` in tracked capitals, rows with `Switzerland · AI 2` and boxed treaty badges | 1, 4 | major | 6 |
| Cities list (menu) | Desktop table turned into cards: checkboxes, `SORT BY` select, a 3×2 grid of tracked labels over numbers per city, `Cities | Army` boxed tabs | 4 | major | 4 (menu) and 2 |
| City (tap a city) | The build tray is close to the spec (art cards, cost and turns), but the head is a desktop strip (`Bern +14 11 1 2`), `Choose what Bern builds` and `All builds & Buy ↗` sit on one line, the queue line reads `Granary · Waiting in queue ×`, and the full city sheet is the desktop `CityPanel` behind a grey grip | 1, 4 | major | 2 |
| Unit tray | Matches the spec (miniature, health, pips, strength, four orbs, the advisor line inside). Keep | — | — | 1 (done) |
| Unit card (More) | Desktop `UnitPanel` in a sheet under a grey grip: a framed portrait, `You · Ranged ·` caption, `Not promoted` with an empty bar, `Needs orders` in tracked red, label-left number-right stat table with wide gaps | 2, 4 | major | 3 |
| Promotion | A boxed modal over the map and over the alarm chip: `VETERAN PROMOTION · TIER 1` tracked kicker, two beige boxes, `Later` word. It also blocks every other tap until answered | 4, 5 | major | 3 (promotion tray) |
| Aircraft (tap an airbase) | Old phone sheet with the desktop `AirWing` | 4 | major | 3 (built 2026-12-16, issue 2112: `AirTray`) |
| Combat forecast | The map's tile card, re-skinned as a tray; text-heavy | 2 | minor | 3 (built 2026-12-16, issue 2112: forecast strip and target tags) |
| Alarm chip and turn plaque | Clear: `Lucerne under attack` chip; `may fall in about 4 turns / Lucerne` plaque. Keep | — | — | 1 (done) |
| Lens and Map medallions | `Lens: Default` set in 9 px inside a medallion: unreadable, and says nothing a player chose | 2 | minor | 1 follow-up (built 2026-12-17, issue 2137: glyph medallions, `mobile/shell/MapTools.tsx`) |
| Moments (treaty ended) | Full-screen desktop card: banner ribbon, title, a quote, `WHAT IT MEANS NOW` and `COMING NEXT · 1 MOMENT` in tracked capitals, two full-width buttons | 1, 4 | major | 7 |
| First contact, wonder, Age score check, unit intro, naming | Desktop takeovers (same family as above) | 4 | major | 7 |
| Victory and defeat, game report | Desktop plates and charts | 4 | major | 7 |
| Title | Phone design of 2026-12-11. Keep, with the spec's three changes | — | minor | 8 |
| Single Player setup | Close to the spec: a people card, an opponents stepper, rows. Rows of `Random people` with a dashed `?` repeat four times for nothing; a `← Back` text link | 3 | minor | 8 |
| Faction picker | Old phone sheet | 4 | major | 8 |
| Multiplayer | Old phone page | 4 | minor | 8 |

## What changes now

- **This turn and its report** (issue 2040, PR 2041, branch `claude/phone-this-turn`; this bullet is the design as audited. It ships in the phone shell with PR 2041 with the review's changes: the tab reads `Last turn` with only the bad-news count and is hidden until a report exists, the rows follow the order Next visits them, and a unit is counted once): a sheet sized to its content. Title `Turn 2` with the year; one two-way control, `3 need you` / `Last turn's report` with good and bad counts; one 52 px row per decision with a painting or emblem, a bold subject, three to six words and where it is; the report as rows in War, Empire and World with each health change coloured from the viewer's side and the place on the second line; `End turn anyway` arms on the first tap and ends the turn on the second; `Next: Scout` is the one filled button. The end-turn review dialog no longer opens for pending decisions from the phone shell.
- **The rubric:** `legatum-ui` gains the phone density rule (the maintainer's words, dated), and `legatum-ui-reviewer` tours the phone shell at 390×664 and 320×568 on every branch that touches a phone screen, with density, one bottom surface, one filled button and "desktop in disguise" as checks.

## What follows, in order

Ordered by how often a player meets the screen, each its own issue and pull request:

1. **Menu sheet** (increment 4, rest; built 2026-12-16, issue 2047, `app/src/mobile/sheets/MenuSheet.tsx`): spec section 13, replacing the popover; Cities is a row with a count. It opened the desktop cities panel (`citiesOpen`) until the phone Cities and Army list was built (2026-12-16, issue 2111, `app/src/mobile/pages/EmpireListPage.tsx`).
2. **Promotion tray and unit page** (increment 3; land units built 2026-12-16, issue 2053, `mobile/trays/PromotionTray.tsx`, `mobile/pages/UnitPage.tsx`): the promotion choice as a tray, never a modal over the map; More as a phone unit page of icon-and-number stats. Aircraft promotion, the air tray, target tags and the forecast strip followed in 3b (issue 2112), and `PromotionModal` no longer mounts in the shell.
3. **City tray and city page** (increment 2; built 2026-12-16, issues 2060 and 2111, with the aim tray for buying a tile or placing a wonder, `app/src/mobile/trays/TileAim.tsx`; the leftovers, issue 2138, 2026-12-17: the rival city tray `trays/CityLookTray.tsx`, the page's Raze, offers and locked wonders, an improvement's tile aim, upgrade chains, `pages/WherePage.tsx` and upgrades in the Army list).
4. **Research page** (increment 5; built 2026-12-16, issue 2082, `mobile/pages/research/ResearchPage.tsx`): one header line, no `+` boxes, the queue as the dock.
5. **Race, ledger and diplomacy pages** (increment 6; built 2026-12-16, issue 2083, `mobile/pages/race/`): no tracked capitals, no empty banners, one empire per screen.
6. **Moments and the end** (increment 7; built 2026-12-16, issue 2084, `app/src/mobile/moments/`): painting, kicker, title, three lines, one filled button. The alarm plates (a treaty ended, war declared) are the war and peace plate of increment 6.
7. **Settings, guide, picker and multiplayer** (increment 8).

Each lands with its 390×664 and 320×568 shots beside the prototype screen and passes the new reviewer checks.

## Reproducing the tour

`tools/ui/phone-tour.mjs` drives the shell through the store and taps (a new game, then the three saves) and writes one PNG per state to `app/test-results/phone-tour/` (`node tools/ui/phone-tour.mjs`, after `scripts/build-web.sh --skip-wasm`). `legatum-ui-reviewer` runs it on phone changes. The checked-in proof is the e2e specs: `e2e/mobile-shell.spec.ts` (clear map) and the `e2e/phone-*.spec.ts` set (PR 2041 adds `e2e/phone-this-turn.spec.ts`). Env vars: `OUT` (output folder), `PHASES` (a comma list of `new,late,air,mid,pre`), `CHROMIUM` (browser path); an optional argument limits it to one size. Playwright in a cloud session needs `executablePath: '/opt/pw-browsers/chromium'` when the app's Playwright version differs from the installed browser (`docs/learnings/2026-12/16-phone-tour-browser-path.md`).
