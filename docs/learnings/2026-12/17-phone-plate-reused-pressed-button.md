# A plate that follows a plate can inherit the pressed button

**Date:** 2026-12-17

On the phone shell the campaign dispatches are plates drawn by one `Plate` component. Tapping `Keep attacking` on the stalled plate closed it, and the fallen plate rendered in the same React position with the same dock shape, so React reused the button element under the thumb for `Next: Berea`. That element kept the press feedback (`scale: .97`, `feel/pressFeedback.css`), and the new primary measured 42.7 px instead of 44 until the next touch (`e2e/phone-combat-leftovers.spec.ts` caught it).

- Key a plate's root by what it shows (`<section key={testid}>`), so a new plate gets new buttons.
- The same applies to any two sheets or plates that show one after another with a button in the same place.

Two more traps from the same work (issue 2142):

- `m-sheet` rises in with an opacity animation (`m-rise`, 200 ms). A screenshot taken right after a sheet opens shows the tray and the turn plaque through it. That is the animation, not a see-through panel. An e2e count of "visible filled buttons" also counts the covered turn plaque (`:visible` ignores what covers it). Count only the buttons that `elementFromPoint` reaches at their centre.
- A sheet opened over an aimed map (the Why sheet over the forecast strip) must sit inside an element with `data-map-aim`, or the map's outside-tap listener clears the aim when the sheet is tapped, and the strip under it goes away.
