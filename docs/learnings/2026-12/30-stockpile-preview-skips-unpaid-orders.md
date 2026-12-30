# A preview of this turn's orders must skip the ones that can't be paid for

2026-12-30, #4200. The app added up the materials of every queued order, including orders the engine refuses, so a chip's tip could read "You have -10". Subtract orders one at a time in the engine's order of payment (units, then cities, then aircraft by id), and leave out each one the rest can't cover. The Rust version is `crates/client/src/stock.rs::PlannedStock::after`; the app must match it.
