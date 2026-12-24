# The iPhone's Declare War page named an empire you hadn't met

Date: 2026-12-24
Issue: #2805. The web's half: `23-war-plate-names-an-unmet-empire.md`.

- **Cause:** `empire_of_team` in `crates/native/src/unit_orders.rs` used `empire_of_player`, which never checks contact.
  In Rust use `founding::empire_if_met`, and `look::kind_name` for a unit: "Legionary" gives Rome away.
- **The fight on that page, web and iPhone** (fixed after): it was worked out on a view where the War is already declared,
  and War counts as contact, so a stranger's unit an ally shows you was still named. `fight_card` now takes the real view
  and only its forecast counts the War. The web's `withQueuedWars` keeps a list of the `strangers` instead, because its
  forecast needs the War for more than names.
- **Core's strength table names the people too:** its first line is the unit's own name. Both cards swap it. A line for a
  rule only one people has can still give them away.
