# Build now on a queued wonder was refused (2026-12-23)

A wonder names its tile, so "The Marib Dam on tile A" and "on tile B" are two items. `queue_after_build` (TS
`queueAfterBuild`) dropped the copy already queued only when the items were equal. Building a queued wonder now on
another tile sent a queue with the wonder in it twice, and the core refused the order ("already stands in this city").
Both sides now compare wonders by building. When code asks "is this already queued?", compare a wonder by its building,
not by its item.

A page that tries every offered button against the engine found it (`the_page_offers_only_what_the_engine_takes` in
`crates/native/src/production_page.rs`, every people over several turns). Its own false alarms were a session that
ignores requests to open a page while a moment waits, and a city lost to a rival halfway.
