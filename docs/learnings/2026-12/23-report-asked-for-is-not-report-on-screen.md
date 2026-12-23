# A report asked for is not a report on screen

Date: 2026-12-23
Issue: #2535.

`reportOpen` in the store means the turn report was asked for. A turn with news sets it at once, while the fights and story cards still hold the report back. On a computer, anything that gives way to the report must also check `useReportHeldBack()` (`TurnReport.tsx`); the phone's Losses notice still hides as soon as the report is asked for.

- **Losses card:** it hid as soon as the report was asked for, so in a window up to 800 px tall, where the report waits for every story card (#2830), neither showed until the last card ended. It now shows as its strip under a timed card.
- **Show on map:** the press that closes the last card also opens the report, which could cover the place. A card now asks the camera to keep the place clear (`jumpTo(at, true)`), as the report's own lines do. This works because the camera measures the panels after that press has drawn the report.
- **Over 800 px tall** the report is already up under the card, so when the card left, the report first stood over the empire ribbon and dropped below it a frame later, after the camera had measured it. `TurnReport.tsx` now measures the ribbon again as the card leaves. `report-beside-card.spec.ts` checks the place at three window sizes.
