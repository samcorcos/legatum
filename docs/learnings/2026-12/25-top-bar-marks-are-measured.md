# A mark beside the top bar's research cell needs its own compaction step (2026-12-25)

`fitTopBar` (`app/src/ui/TopBar.tsx`) hides secondary text step by step until the research cell fits, but it can only
free what a step covers. The marks right of that cell (an online game's connection, an Age card's "+1 VP available")
keep their width, and the research cell is the one that shrinks, down to nothing. At 700 px with the treasury warning,
"+1 VP available" covered "Choose a technology" and a resource; `topbar.spec.ts` never staged an Age card, so it passed.
A `max-width: 760px` rule had fixed the same crowding for the connection alone, and the prompt was cut again at 761 px.

What the bar holds varies, so give a new mark a step in `TOP_BAR_COMPACTION`, not a media query, and stage it in
`topbar.spec.ts` with the treasury warning and four resources.
