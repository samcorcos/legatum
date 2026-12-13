# Phone Single Player setup: rows and a stepper, not a table squeezed narrow

2026-12-11. The phone setup was the desktop seats table re-gridded into two lines per seat: a boxed faction
select, then You/AI and name fields and a Team select under it. On an iPhone that read as a web form, and the
player's own portrait showed as an empty circle.

- A table re-gridded with `nth-child` keeps every desktop control. The phone needed a different component
  (`screens/lobby/PhoneSoloSeats.tsx`) that edits the same lobby through the same helpers (`setSlot`, `addSlot`,
  `removeSlot`), so the game it builds cannot drift from the desktop one.
- The empty portrait: `PortraitRoundel` defaults to `loading="lazy"`. In the iPhone app's WKWebView the faction
  button's lazy image (on screen from the first frame, inside a scrolling page) stayed blank. Controls on screen
  at once now pass `eager`.
- A `<figure>` inside a flex column with `min-height: 0` and `overflow: hidden` shrinks to 0 px: the sheet's
  banner rendered with no height until its children got `flex-shrink: 0`.
- Each `FactionPicker` keeps its own closed `<dialog>` in the DOM, so tests and scripts must scope to
  `dialog[open]` before looking for a tile.
