# Phone views: a stacked master-detail grid drew its parts over each other (2026-12-11)

- **Diplomacy on a phone** stacked its two columns with `.diplo-grid { display: flex; flex-direction: column }` but kept the
  grid's `flex: 1 1 auto; min-height: 0` and the columns' `min-height: 0`. Inside a scrolling body the grid shrank to the
  screen, its parts shrank with it, and their content overflowed visibly on top of the next part (the empire page drawn
  over the list). A stacked layout that should scroll as one page needs `flex: none; min-height: auto` on the container and
  its parts, so they grow and the body scrolls. Look for this pattern wherever a desktop split view is stacked for phones.
- **Wide tables on a phone**: the score ledger (empires across) and the game report's statistics stay tables and pan
  sideways with the first column `position: sticky; left: 0`. A `colSpan` row (section heads, an opened row's detail)
  spans the whole wide table, so its content needs its own `position: sticky; left: 0; width: 100vw` or it runs off-screen.
- **Table rows as cards**: the Cities and Army tables become one card per row on a phone with `display: block` on
  table/thead/tbody and `display: flex; flex-wrap: wrap` on each `tr`; the column names come from `data-label` on each
  cell (`td::before { content: attr(data-label) }`), which keeps cell text unchanged for tests.
- `touch.css` sets every checkbox to 24 px on a coarse pointer; wrap one in a `<label>` that fills its cell for a 44 px target.
- All phone rules for these views are in `app/src/ui/phoneViews.css` under `(max-width: 699px)`, prefixed with `html` so
  they win over component sheets that load later in lazy chunks.
