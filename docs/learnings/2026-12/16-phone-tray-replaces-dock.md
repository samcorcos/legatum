# Phone: the selection tray replaces the turn dock (2026-12-16, #2013)

First mobile-native slice after the Tacticus study (`15-tacticus-phone-study.md`): the advisor became one floating line, short trays lost the brass edge and handle row, and an open unit, aircraft or city tray stands in the turn dock's place.

## What was not obvious

- **Hiding the dock is not free.** An order only walks on to the next *unit* (`commands.ts::issue` calls `nextUnit`; a Build pick calls `nextDecision`). After the last unit, or after a map move, the tray stays open and the next step (Build, Research, End turn) existed only as the dock's primary. Hiding the dock alone would add a tap per decision (close, then Next): Pillar 3. So the tray carries that one button: `PhoneSheet` offers a slot (`usePhoneWalkSlot`) and `SeatBar` portals its existing primary into it, so label, target and the filled/quiet rule (`stepBack`) stay in one place. CSS keys off the result (`.game:has(.phone-sheet .phone-turn-main)` zeroes `--phone-dock-h`), so an observer's or eliminated seat's bar, which portals nothing, still gets its reserved space.
- **The game opens on a tray.** A new game starts with the capital selected, so turn 1's first screen is the City Build state with no dock. Tests that began with "the dock is visible" now look for `.phone-turn-main`, wherever it is.
- **`:is()` takes its most specific argument.** `touch.css` sizes every control with `:root :is(button, select, input:not(...):not(...), ...)`, which weighs (0,3,1), not (0,1,1): a two-class rule does not beat it. The advisor's × is a real 44 px box on a 40 px line (it reaches up into the gap under the top bar, so the line neither grows nor scrolls), because `e2e/phone-type-and-targets.spec.ts` measures boxes, not hit-area pseudo-elements.
- **"One line" needs two rows of words at 320 px.** "Tap the highlighted card to see the build options." does not fit one row beside the seal and ×. The toast is capped at 40 px and clamps to two 16 px rows.
- **The city tray's ≤ 200 px cap is tight.** With the name over its yields and Next beside ×, the hairline under the head row went: with it the tray was 203 px and scrolled by a few pixels.
- **On a phone the line shows the instruction only.** A lesson's title, reason and detail (and the first-turn pan/zoom line) are not shown anywhere on a phone now. Lessons with no step show their title alone.
- **Lost while a tray is open:** `This turn`, and with it an online game's turn countdown, which lives on that button.

## Clear map (share of a 4 px grid whose topmost element is the map canvas; turn 1, seed 424242)

| Screen | 390×664 before | after | floor | 320×568 before | after |
| --- | --- | --- | --- | --- | --- |
| Map Turn | 66.4% | 77.8% | 70% | 56.8% | 72.8% |
| Unit Selected | 52.9% | 70.3% | 65% | 45.1% | 64.4% |
| City Build | 42.1% | 56.2% | 50% | 29.7% | 48.9% |

`e2e/phone-turn-one.spec.ts` asserts the 390×664 floors on iPhone 13 and Pixel 7, and 70 / 62 / 46 on the 320 px iPhone SE.
