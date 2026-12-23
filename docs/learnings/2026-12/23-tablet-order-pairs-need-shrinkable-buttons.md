# On touch screens, a button beside its ⓘ must be able to shrink (2026-12-23)

- On a touch screen `Tip` puts a 44 px ⓘ beside each explained button. A button with `width: 100%` and `flex: none`
  then pushes its ⓘ out of the panel, where it is cut off. Skip this turn did this at every tablet size.
- `flex-wrap: wrap` in the 52 px top bar hides overflow from `useTopBarCompaction`: the text wraps to a second line
  instead of overflowing, so the bar thinks it fits and the label is cut off at the top. Keep top bar cells on one row.
- Centre a stretched top bar cell with `align-content`, not padding: the year's font shrinks on a crowded bar.
- The checks are in `app/e2e/observer-timelapse.spec.ts` ("touch tablet") (#2535).
