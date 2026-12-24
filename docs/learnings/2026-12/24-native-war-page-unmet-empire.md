# The iPhone's Declare War page named an empire you hadn't met

Date: 2026-12-24
Issue: #2805. The web's half: `23-war-plate-names-an-unmet-empire.md`.

- **Cause:** `empire_of_team` in `crates/native/src/unit_orders.rs` used `empire_of_player`, which never checks contact.
  In Rust use `founding::empire_if_met`, and `look::kind_name` for a unit: "Legionary" gives Rome away.
- **Still open, web and iPhone:** the fight on that page is worked out on a view where the War is already declared, and War
  counts as contact. So a stranger's unit that an ally shows you can still be named there. `fight_card` would need the
  real view's contact passed in.
