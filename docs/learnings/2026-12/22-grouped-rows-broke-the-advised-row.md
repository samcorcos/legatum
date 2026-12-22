# Grouping picker rows broke the row the advisor points at (2026-12-22, #2354 with #2538)

The native advisor rings a build row by looking for the planned item among the rows. #2538 made a wonder or an improvement
one row for all its tiles, so a plan for any tile but the row's first matched nothing: no ring, and the row's tap would have
built on another tile. Both branches passed their own tests, and the files merged without a conflict there.

The picker now shows the planned tile first in the row the advisor says to tap (`PickerRow::show` in
`crates/client/src/pickers.rs`, called from `crates/native/src/session.rs`). When rows are grouped, check everything that finds a row by its item.
