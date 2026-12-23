# 2026-12-22: a phone sheet drawn inside a floating bar is only as tall as the bar

On phones, "Seen by" (whose view a watcher sees) opened as a 36 px strip inside the playback bar, so nobody could pick a view. `.m-sheet` is `position: absolute`, and so is the bar (`.m-fl`) that held its button, so the sheet was laid out inside the bar.

A sheet opened from a button in a floating part goes on the shell: `createPortal(sheet, document.querySelector('.m-shell'))` (`app/src/mobile/shell/PlaybackBar.tsx`). Test that a row is in the viewport and can be tapped; "visible" is true of a clipped sheet too (`app/e2e/observer-timelapse.spec.ts`).
