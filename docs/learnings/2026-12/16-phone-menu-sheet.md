# Phone menu sheet: a bridge rule outlives its bridge

Date: 2026-12-16. Issue 2047.

- `mobile/legacy.css` reset everything in the menu medallion's slot (`.m-menu-slot > * { border: 0; padding: 0; position: static }`) so the desktop menu button could be drawn as a medallion. It loads after `kit/mobile.css` with the same specificity, so the shell's own medallion in that slot lost its ink edge until the bridge rule went. When an increment replaces a bridged part, delete its `legacy.css` block in the same change, or the new part inherits the old part's overrides.
- The desktop menu (`ui/GameMenu.tsx`) also runs the active-play clock that records each turn's play time. Replacing the menu in the shell would have silently stopped it; the clock is now `useActivePlayClock()`, called by whichever menu is on screen.
- The shell is never shown to a read-only observer (`GameScreen`: `!isReadOnlyObserver`), so the menu's god-view Research row is kept by `menuRows.ts` and tested, but not reachable in the shell yet. Live game feedback is desktop-only (`GameMenu` hides it on a phone, `LiveFeedbackPill` renders nothing there), so the phone menu has no row for it.
