# Show on map on a story card keeps the place clear of the turn report

Date: 2026-12-23
Issue: #2535.

- **Fault:** the press that closes the last story card also opens the turn report, which could cover the place the player asked to see. A card now asks the camera to keep the place clear (`jumpTo(at, true)`), as the report's own lines do. The camera measures the panels after that press has drawn the report.
- **Over 800 px tall** the report is already up under the card. When the card left, the report first stood over the empire ribbon and dropped below it a frame later, after the camera had measured it. `TurnReport.tsx` now measures the ribbon again as the card leaves. `report-beside-card.spec.ts` checks the place at three window sizes.
- **Dead end:** showing the Losses strip under a card while the report waits (`reportOpen` is set but the report is held back). At 1440x900 pressing the strip's button releases the report on pointerdown, which removes the strip before the click lands. At 1000x600 the replay it starts plays behind the report, because the card steps aside and stops holding it. The report lists the same losses once the cards end, so the strip stays hidden while the report is due.
- **Testing:** press a story card's buttons with the report due and a real pointer; a DOM `click()` skips the pointerdown that can remove the button.
