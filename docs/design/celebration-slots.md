# Celebration overlay slots

The game screen declares these slots with `data-overlay-slot`; the geometry is in
`app/src/styles.css` and `app/src/touch.css` (on a phone, the shell's `app/src/mobile/shell/shared.css`). `celebrate.css` owns only celebration styling.
All celebration tiers use the same reserved story lane.

| Slot | Wide viewports | Compact viewports (960 px and below) |
| --- | --- | --- |
| `top-bar` | Gold, Science, Research, Turn, Menu | Phones include the race pill, with strategic supplies on a separate row when available |
| `victory-race` | 320 px right column | Below 700 px, tap the top-bar score or hold countdown for the full race and coalition controls |
| `story` | Left of the VP column; beyond the left selection dock on wide desktop | Compact banner below the top bar and supplies on phones, at most 184 px / 25% of viewport height; major adds a gold band and crest glow, legendary a gold caption strip and rays. From 700 px it starts just under the top bar and stops short of the Victory race sidebar |
| `story-report` | Same horizontal reservation as story; below any remaining card and overflow chip in a window over 800 px tall; up to 800 px it waits until the cards end; below the fight strip while your fights play | On a phone it waits until the strips end, then opens as the This turn sheet; from 700 px wide, in a window up to 800 px tall, it waits until the cards end; from 700 px it takes the selection dock's place and hides the open panel, and the minimap in a window 700 px tall or less |
| `story-hint` | Existing centered hint slot; waits for celebrations | From 700 px, the same centered slot (a 280 px card, never the window's width; `app/src/ui/Advisor.css`), shifted left where it would reach the turn button, or a free side of the map when that slot covers a side panel; on a phone, one line above the bottom surface (`app/src/mobile/shell/shared.css`) |
| `counter-flight` | Pointer-transparent layer above the cards and HUD, clipped out of the VP race | Same clipping; hidden counters are never flight destinations |
| `selection-dock` | Left column / bottom unit bar | Below the card/chip while they remain, otherwise below the top bar and supplies on phones; choosing a unit interrupts celebrations |
| `turn-dock` | Bottom right | Existing bottom turn controls remain usable |
| `map-preview`, `map-compass` | Map-local context and decorative compass | A map gesture interrupts the story before opening a preview |

**Tech unlock card (the one exception to the lane).** Every technology you finish earns a centred
card (`.moment-card.unlock`), not a lane card: it is `position: fixed` over the map, raised above every dock
(`.moment-lane:has(.moment-card.unlock)` takes z-index 12), with a pointer-transparent scrim, and it declares no
overlay slot. It is held until the player acts: no timer, and no click, map pan or opened report closes it
(`interrupt` is a no-op while it is up). Only its own controls, Esc and Return close it, and each closes only
itself, never the cards queued behind. Return takes its primary ("Show <item> in <city>"; "Choose research" when
research is idle and nothing can be built; else "Continue"); with idle research and a building to show, "Choose
research (T)" sits beside Later. Return and Esc are consumed, so End Turn and the map do not also act, and the
dock's own Return badge is hidden meanwhile. End Turn stays clickable under it. While any `<dialog>` is open the
card waits (it is not rendered, so it never hides behind the dialog, and Esc goes to the dialog first), then
returns. The turn report's "researched X · unlocks Y" line reopens it (`unlockReopen` in the store; it plays
alone). A research finishes at most once per empire per turn, so there is at most one such card per turn; a
partner's tech stays a small lane card. There is no "No benefit" card: a tech that gives a faction nothing is skipped at game start (rules 49, `data::skipped_techs`), so every researched tech has something to show.
Reduced motion removes the arrival and ray animation like every other card.

**Era-up takeover (the second exception).** Your own `EraEntered` holds a full-screen takeover
(`.era-takeover`, `position: fixed; inset: 0`; `.moment-lane:has(.era-takeover)` takes z-index 80) that covers the HUD and
declares no overlay slot. It follows the unlock card's contract: no timer, a click or map pan never closes it, Return takes
its primary ("Choose research" when nothing is queued, else "Continue"; research picked in pending orders while the card waited counts as queued, `celebrate/researchSettled.ts`, which does the same for the unlock card) and Esc is Later, each closing only itself, and it
waits behind any open `<dialog>` and returns. It is local to the viewer's screen, so it never blocks a teammate's turn.
`handleOverlayKey` (`gameplayKeys.ts`) treats it like an unlock card, so the open turn report does not eat its Esc or Return.
The animation is under 3 s and every key or the button skips it at once; reduced motion shows the finished scene. The
sting is the organic japan (`fanfare.legendary`) through `soundHooksForMoments`.

The report's requested-open state is retained while the provider holds the story slot;
it becomes visible after the **first** card expires, on a tap that ends it, or on a tap outside the lane or Escape. Later cards continue
in the lane above the report. Up to 800 px tall no whole report line fits under a card, so there the
report waits until the cards end (#2535). While your fights play one at a time, an open report starts
8 px below the fight strip, or lower where it must also clear the leader ribbon. The first Escape then only
skips the fights; the next closes the report (#2428). On a phone, This turn waits for the fights only when a story or an
alarm is waiting for them too. Tapping a card's text or Show on map ends that card and releases the report (in a window over 800 px tall) without ending
the sequence. On a phone the report waits for every strip, and tapping a strip shows its place and puts a due report away,
because its sheet would cover the map (#2535). So does a press on the map, and pressing any other control of the phone shell outside the story's own pieces, except the turn medallion, which opens the report. Opening the report explicitly ends a sequence
of timed cards; under a card that waits for the player, or while your fights play, those stay and the report
opens when the story lets it. First-game hints wait
until all cards end, even when no report was requested. Outside controls interrupt on click,
so moving the phone dock cannot steal an in-progress tap; map gestures interrupt on pointer-down. The overflow chip exists
only during a sequence and counts only notable-and-above moments.

Cards do not steal focus. Show on map is always a bordered primary link, including on
phones; it uses the existing interruptible 380 ms camera pan, leaves the place clear of the panels
(on a computer, including the report when the same press opens it; on a phone a due report is put away, #2535)
and closes the card.
Legendary alone can also pan automatically (380 ms) to keep its celebrated tile, and a city's whole banner there
wherever a spot fits it, clear of the measured cards, report and controls; if that is already clear, the map stays put. Reduced motion snaps
that adjustment. Reduced motion uses static rays, a fixed ruin mark/reveal boundary, the Scout
at its real neighbor, and static counter deltas. No camera or counter flight is animated in that mode.

`app/e2e/celebrate.spec.ts` checks the atlas look across `1000 × 600`, `1024 × 900`, and `1440 × 900` viewports: it captures every visible tier (`minor`, `notable`, `major`, `legendary`), verifies End Turn stays clickable and the three-card cap / `+N more` report handoff work, tests card/text bounds throughout arrival against the VP race and open panels (`1024` and `1440` px), checks report deferral and legendary city-tile clearance (`1440` px), audits compact contrast (`1000 × 600`), verifies real first-turn ruin feedback and reduced motion, and checks cleared barbarian camp cards, the barbarian raid film and looted-city card, leader-ribbon clearance in an 8-empire game, moment vignettes, reward emblems, and the own-tech unlock card.
