## 2026-12-16: tap-again on a map picker needs the double-tap zoom off, and an opt-in so desktop keeps one click

- **Cause.** The phone shell's tile aim (issue 2111) asks for a tile twice: the first tap previews it, the second orders. The map's touch handler (`map/MapCanvas.tsx::touchHex`) turns any second tap on the same spot within the double-tap window into a 1.5x zoom before it reaches `pickerClick`, so a player who taps the previewed tile again quickly zooms instead of buying.
- **What changed.** `touchHex` skips the double-tap zoom while the store's `place` is open. The preview lives on that same state (`place.preview`), and `pickerClick` previews first only when the placement was opened with `preview: null` (the shell's `useCityOrders`); the desktop city panel and the old phone layout open it without the field and still order on the first click, with no flag read in the map code.
- **Evidence.** `e2e/phone-tile-aim.spec.ts` taps the previewed tile again at once and checks the camera zoom did not move and the `BuyTile` order is there.
- **Rule.** Any new tap-again confirmation on the map must check what the double-tap zoom does with the second tap.
