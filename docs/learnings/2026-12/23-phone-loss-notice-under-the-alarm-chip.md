# The phone's loss notice sat under the city alarm chip

Date: 2026-12-23
Issue: #2535.

- **Fault:** the notice was drawn in the story lane, which starts at the same height as the "under attack" chip and the
  supply rail and lies below both. With a city under attack only its › and × showed.
- **Fix:** it joins the shell's notices column by portal, as the story strips do. A phone line about what happened goes in
  that column (`mobile/shell/Notices.tsx`); nothing new goes at `--story-top`, where the chip and the rail stand.
- **Moving there has two traps:** the column paints over full pages (Race, Research), so a line with no timer hides under them;
  and the map keeps clear only of `.m-fl` parts, so the line needs that class.
- **Same issue:** a press on the map while strips play ended them, which released the due report over the map. The press now
  puts the report away first, in the same listener: a second listener can run after the sheet has already opened.
