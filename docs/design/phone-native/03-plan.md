# Phone-native build plan

Date: 2026-12-15. Issue 2008. Builds `02-spec.md`. Ordered by how much each step changes what the phone looks and feels like. Each step ships a game you can play from title to victory on a phone.

## Rules that keep it from sliding back into desktop CSS

Every pull request in this plan is held to these. A reviewer rejects on any one.

1. **New files only under `app/src/mobile/`.** The pull request adds no `@media` width query and no `usePhoneLayout()` call anywhere.
2. **The import boundary is linted** (`no-restricted-imports`): `mobile/` never imports a desktop `.tsx` or a stylesheet outside `mobile/` and `brand/`.
3. **Logic is moved, not reached for.** If a tray needs a rule that lives in a desktop component, the same pull request moves it to a pure module both sides import, with its tests.
4. **Each pull request deletes what it replaces.** When the unit tray lands, the phone rules for `UnitPanel` and its `usePhoneLayout()` branch go in the same change. `app/src/mobile/boundary.test.ts` holds the two counters (phone media queries, counting `max-width: 699px` and `max-width: 700px` together: 73 today, 65 and 8; `usePhoneLayout()` components: 35 today) and fails if either goes up (since increment 9 they are pinned at 0 and 1).
5. **The prototype screen is the acceptance picture.** The pull request posts its 390×664 and 320×568 shots beside the matching prototype screen. Differences are explained or fixed.
6. **Budgets are asserted, not eyeballed:** `e2e/mobile/clear-map.spec.ts` checks the floor for every state the pull request touches, and that each state has at most one filled action.
7. **Tokens only.** A colour that is not a `tokens.css` value fails review. No brass, no gradient on chrome.
8. **Process as usual:** issue and draft pull request before work, `ci-ok` green, `legatum-ui-reviewer` on every one, `legatum-advisor-reviewer` on anything that moves a control the advisor points at, `legatum-plain-language-reviewer` on changed text, peer merge by another model family.

## Increments

### 1. Skateboard: the map screen and the unit tray
The whole new shell, with everything not yet rebuilt opening today's phone dialogs from the new chrome. This is the step that changes the feel: it removes every bar.

- `MobileGame` root behind a flag (on by default in the playtest build), one branch in `App.tsx`; increment 9 removed the flag.
- `kit/`: Plaque, Medallion, Coin, Orb, Tray, Toast, Stat, Meter, Slip, `mobile.css`.
- `Hud`: treasury plaque, race pill (with the hold state), research medallion, menu medallion, supply rail, alarm chip.
- `CommandCluster`: turn medallion with the pending count, Next plaque, End turn.
- `Toast`: the advisor's instruction line from `advisorModel`, with the ring on the map or control. The advisor card does not render in `MobileGame`.
- `UnitTray` and `AimStrip`: orbs from a moved `unitLead`, move by tap and tap again.
- Renderer (`map/`, touch presentation): units with orders recede; reach wash; the confirm mark from PR 1918 stays.
- Research medallion, race pill, a city tap, the menu and This turn open the current phone dialogs for now.
- Proof: clear map ≥ 70% on turn and ≥ 65% with a unit selected; `e2e/mobile/turn-one.spec.ts` plays turn 1 by the toast.

**Shows:** prototype screens `hud`, `hud-hold`, `hud-end`, `toast`, `unit`, `move` running on a phone.

### 2. Scooter: cities
`CityTray`, `BuildDetail`, tile aim (buy a tile, place a wonder), `CityPage`, and the phone Cities and Army list the menu's Cities row opens. Deletes `phoneCitySheet.css`, `phoneBuildTray.css`, `PhoneNextBuild`. Proof: city selected ≥ 50%.

**Built (2026-12-16):** 2a, issue 2060 (PR 2061): `CityTray`, `BuildDetail`, `CityPage`. 2b, issue 2111: the aim tray for buying a tile and placing a wonder (`trays/TileAim.tsx`, tap to preview, tap again or the one filled button to order) and the phone Cities and Army list (`pages/EmpireListPage.tsx`) behind the menu's Cities row. `phoneCitySheet.css`, `phoneBuildTray.css` and `PhoneNextBuild` are not deleted: the old phone layout still used all three (and the shell's Next pill rang through `notePhoneNext`), so increment 9 removed them. Not built in 2b: tile aim for an improvement, and upgrade actions in the Cities and Army list; both built with the city leftovers (issue 2138, 2026-12-17), which also replaced the city page's Full city sheet (`LegacyCityPanel`: Raze, where to build, upgrade chains and Byzantium's offer are on the page and the build detail) and the old sheet for a rival's city (`LegacySelectionSheet`, now `trays/CityLookTray.tsx`).

**Shows:** `city`, `build`, `buytile`, `citypage`.

### 3. Scooter: combat
Target tags and the forecast strip (pure forecast model moved out of `ForecastCard.tsx`), `AirTray` with strike aim and the target list sheet, `PromotionTray`. Deletes the phone forecast sheet and the promotion modal's phone path.

**Built so far (3a, 2026-12-16, issue 2053):** `PromotionTray` and `UnitPage` (`mobile/trays/PromotionTray.tsx`, `mobile/pages/UnitPage.tsx`), with the logic they share with desktop moved to `promotionChoices.ts` and `unitNotes.ts`. In the shell `PromotionModal` is mounted `airOnly`, so aircraft keep the old card, and the old phone layout still used it (removed in increment 9). Still to build (3b): target tags and the forecast strip, `AirTray` and the aircraft promotion on the tray, which then deletes the `airOnly` path. A campaign member's army card still opens the old card until increment 6.

**Built so far (3b, 2026-12-16, issue 2112):** target tags (`map/targetTags.ts`), the forecast strip (`mobile/trays/ForecastStrip.tsx`) on a pure model both layouts import (`forecastModel.ts`), `AirTray` with strike aim and the target list (`mobile/trays/AirTray.tsx`, its choices shared with desktop in `airWing.ts::airChoices`), and aircraft promotion on `PromotionTray`; the shell no longer mounts `PromotionModal`, and the shell's forecast no longer uses the map's tile card. `Why?`, the air tray's More and targets at Peace were still on older screens then; they are built below. The old layout's phone forecast sheet went in increment 9.

**Built (3b leftovers, 2026-12-17, issue 2142):** `Why?` is the phone Why sheet (`mobile/trays/WhySheet.tsx` on `forecastWhy.ts`), More is the air wing page (`mobile/pages/AirWingPage.tsx`), and a target at Peace opens the race page's war plate; campaigns are native (This turn's rows, the offer and dispatch plates, the unit page's section, `mobile/campaigns/`), so the old card is gone from the shell, and `legacy.tsx` exports no forecast, air or unit card. Also: the advisor's War odds use `warForecast`, the air wording `Strikes when the War starts`, a one-line occupation warning, and the strip names sides by unit.

**Shows:** `targets`, `forecast`, `siege`, `air`, `strike`, `promote`.

### 4. Bicycle: the turn
`ThisTurnSheet` with the armed End turn anyway, `TurnReportPage`, `MenuSheet`. Deletes `EndTurnConfirmation`'s phone sheet and the phone dock rules in `SeatBar`.

**Built (2026-12-17, issue 2136):** the leftovers. Account and Load an earlier turn are pages, the end-turn review is This turn's second tap, the faction goal and the online seats are This turn rows with the goal's confirm a plate, and a turn that will not finish is a plate. `EndTurnConfirmation`'s phone sheet went in increment 9.

**Shows:** `thisturn`, `report`, `menu`.

### 5. Bicycle: research
`ResearchPage`: era scrubber, now-researching card, era lists, open-in-place cards, queue dock.

**Built (2026-12-16, issue 2082):** `mobile/pages/research/ResearchPage.tsx`; spec section 10.

**Shows:** `research`.

### 6. Motorcycle: race and diplomacy
`RacePage` (Race, Score ledger, Quick deals), `EmpirePage`, `DealPage`, `OfferSheet`, `WarPeacePlate`.

**Built (2026-12-16, issue 2083):** `mobile/pages/race/` (`RacePage`, `EmpirePage`, `OfferSheet`, `DealPage`, `WarPeacePlate`, mounted by `RaceLayer`); spec section 11.

**Shows:** `race`, `ledger`, `empire`, `deal`, `offer`, `war`.

### 7. Motorcycle: moments and the end
`RevealPlate` for wonders, Ages with the score check, first contact, unit introductions; `EndGamePlate`; `GameReportPage`.

**Built (2026-12-16, issue 2084):** `app/src/mobile/moments/` (spec sections 12 and 15), with the shared logic moved to `celebrate/momentActions.ts` and `gameOutcome.ts`. The desktop takeovers stay for desktop; the timed moment cards, the tech unlock card, the VP takeover and the raid film are still the lane's own in the shell, and `Pay the price` still opens the older Pay plate (`ui/ageCard/payDialog.ts`, as the Race page's `Pay` does); the race increment did not rebuild it.

**Finished (2026-12-17, issue 2139):** the Pay plate, the free-technology page, the alarm plate, a rival's one-line notice, the name plate, and the unlock, VP, raid and strip moments (spec sections 6, 10, 11, 12). The shell mounts none of the desktop dialogs they replace (`AgePayDialog`, `FreeTechsPrompt`, `FreeTechPicker`, `AlarmScreen`, `EraNotice`, `PeopleIntro`).

**Shows:** `wonder`, `age`, `victory`, `defeat`.

### 8. Car: before the map, settings, rulebook
`SoloSetup`, `FactionPager`, `MultiplayerHome`, `GameRoom`, `SettingsPage` with crafted switches and sliders, `GuidePage`. The title keeps its 2026-12-11 design with the three changes in the spec.

**Shows:** `title`, `setup`, `picker`, `mp`, `room`, `settings`.

### 9. Car: remove the old phone game
Drop the flag. Delete the eleven `phone*.css` files and every remaining `usePhoneLayout()` branch; both counters in `boundary.test.ts` are pinned at 0 and 1. Rewrite the phone section of `legatum-ui` from the spec, update `legatum-rules` where a control moved, and update the advisor's steps.

**Built (2026-12-17, issue 2178; decision `docs/design/decisions/2026-12/17-every-phone-gets-the-shell.md`):** every window under 700 px wide gets the shell, on the web (and in the iPhone app until issue 2611); `mobile/flag.ts` and `ui/usePhoneLayout.ts` are gone. `App.tsx` is the one place that asks (`platform/phone.ts`) and passes `phone` down as a prop; `boundary.test.ts` pins no phone width query in any stylesheet and `App.tsx` as the one caller. The eleven `phone*.css` files are deleted: the rules the title, a seat in a running online game, the loading screen, the crash card and "Replace your saved game?" still need moved to `mobile/pregame/beforeMap.css`, scoped to `<html class="m-phone">`, and the phone rules of the takeovers the shell still mounts (the alarm, the hold, the VP takeover, the score check, peace talks, the free technology picker) are scoped to `.mobile-game`. `PhoneSheet`, `PhoneNextBuild`, the phone dock, the phone forecast sheet, the unit card's peek, the aircraft peek and the phone Score ledger are gone. What was left of `mobile/legacy.tsx` and `legacy.css` is `mobile/shared.ts` and `mobile/shell/shared.css`. A watched game (AI vs AI, or an eliminated player's spectator view) gets the shell's playback bar (`mobile/shell/PlaybackBar.tsx`: step back, Play or Pause, step forward, speed, whose view) in place of the command cluster; recording, the clean map and fit-world stay desktop tools.

## Order and timing

Increment 1 goes first and alone: it creates the shell and the kit that everything else stands on. Increments 2 to 8 then touch separate folders (`trays/`, `sheets/`, `pages/research`, `pages/race`, `moments/`, `pregame/`) and run as seven lanes at once. `BottomSurface` and the overlay stack take registrations, so two lanes never edit the same lines. Lanes 1 and 3 are the only ones that touch `map/`.

| Step | Lanes | Earliest merge |
| --- | --- | --- |
| Decision recorded, issues opened for increments 1 to 9 | lead | 2026-12-16 morning |
| 1. Skateboard | one agent, direct | 2026-12-16 evening |
| Your phone check of 1 | you | 2026-12-17 morning |
| 2 to 8 | seven lanes in parallel | 2026-12-17 to 2026-12-18 |
| Your phone check of each lane as it merges | you | rolling, 2026-12-18 |
| 9. Removal and skill rewrite | one agent | 2026-12-19 |

These dates are the fastest realistic schedule, not a promise. Writing the code is not what limits it. What does:

- **Your hands on a real phone.** Each increment needs your reaction before the next builds on it. Increment 1 most of all: if the shell feels wrong, seven lanes inherit it.
- **The two-key merge queue.** Seven UI pull requests each need a tour at two sizes by `legatum-ui-reviewer` and a second model family to review and merge. Expect that queue, not authorship, to set the pace on 12-17 and 12-18.
- **Review rounds.** UI pull requests here have usually taken more than one round. Each round is another tour.
- **Unknowns that could add a day:** how much logic is tangled inside `UnitPanel.tsx`, `CityPanel.tsx` and `ForecastCard.tsx` and has to be moved out first, and whether the canvas marks (tags, receded units) cost frame time on a mid-range phone, which `legatum-perf-supervisor` should measure on increment 1.

## What each lane is handed

One issue per increment, each with: the prototype screen ids, the spec sections, the files it must delete, the pure modules it may import, the floors it must assert, and the reviewers it needs. A lane that cannot build its screen without importing a desktop component stops and says so.
