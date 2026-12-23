# Playtest save fixtures

Small saves taken from playtest games and regenerated (`*.current.legatum`) at the current core rules version, so they load under `legatum_core::RULES_VERSION`. A save from an older rules version is refused with an explicit error rather than migrated, so only current copies are kept.

- `p892-alliance-loop-t20.current.legatum` (the alliance-offer loop; `crates/wasm/tests/p892_alliance_loop.rs`)
- `p892-blue-rects-t117.current.legatum` (Switzerland, turn 117; the map-chunk-cache Playwright spec and `current_browser_fixtures.rs`)
- `p892-sea-rect-t141.current.legatum` (Switzerland, turn 141; the same)
- `p892-sea-rect-t141-air.current.legatum` (the same save with a Fighter and a Bomber in Thun and a Bomber in Bern, Thun marked an original capital so its badge sits beside the capital seal; the wing badge crops of `crates/render/tests/pieces.rs`)
- `p893-unseen-attacker-2119.current.legatum` (border-visibility regression; `unseen_attacker.rs`)
- `p893-zoom-scout-t34.current.legatum` (a Mongol Scout on a coast, turn 34; the wheel-zoom spec)
- `p894-rects-t36.current.legatum` (Mongols, turn 37; water drawn on land, a Mac WebKit canvas race; `current_browser_fixtures.rs` and `tools/ui/webkit-mac`)
- `postgame-swiss-win-t203.current.legatum` (a finished game, won by Switzerland on turn 203; its cards of Ages 7 and 8 are marked paid by hand, so today's rules give the winner 10 VP, the target, and the recorded win says "held 10 of 10 VP", where it said 11; the end-of-game specs through `app/src/test/postGameFixture.ts`, `crates/native/tests/game_report.rs` and the iPhone screenshot tour)
- `postgame-team-win-t302.current.legatum` (a finished game of two teams of two on a 24x16 map, played by the AI from every seat on rules 165, archive and AI memory stripped, seat 0 marked human: your team held 20 of 20 VP; `crates/native/tests/game_report.rs` and the iPhone screenshot tour)
- `lists-long.current.legatum` (made from `p893-unseen-attacker-2119`, not a playtest moment: 45 units, some hurt, named, sleeping or moving, a Biplane, and eight cities, four with long names, two idle and one that lost a wonder race; the native lists of cities and units, `crates/native/src/lists.rs` and `mobile/ios/screens/ListsPages.swift`; and city 5's advised build, the eighth row of its list, `mobile/ios/screens/BuildPages.swift`)
- `look-cards.current.legatum` (staged on a 24x16 map by `showcase` in `crates/native/tests/look.rs`, not a playtest moment: Byzantium at War with a walled original capital two tiles from its Archer, two towns of an empire at Peace, one it can afford and one it can't, Iron on a river with and without an enemy on it, and fogged land of an empire not met; the cards of `mobile/ios/screens/LookPages.swift`. After a rules version change, write it again with `LEGATUM_WRITE_SAVE=1 cargo test -p legatum-native --test look tours_save`)
- `siege-constantinople.current.legatum` (made from `p894-rects-t36`, not a playtest moment: Sarai is renamed Constantinople, with Walls at 30 of 100 and 45 health, no garrison, and it is the Mongols' last city; three of your units stand round it, one a Crossbowman, and you play Switzerland; the iPhone's forecast pages, `mobile/ios/screens/ForecastPages.swift`)

The fixtures keep their serialized game and archive data, so each regression exercises the same game JSON the app passes to WASM.
