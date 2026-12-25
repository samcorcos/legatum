# The iPhone's Declare War page named an empire you hadn't met

Date: 2026-12-24
Issue: #2805. The web's half: `23-war-plate-names-an-unmet-empire.md`.

- **Cause:** `empire_of_team` in `crates/native/src/unit_orders.rs` used `empire_of_player`, which never checks contact.
  In Rust use `founding::empire_if_met`, and `look::kind_name` for a unit: "Legionary" gives Rome away.
- **The fight on that page, web and iPhone** (fixed after): its forecast needs the War, and War counts as contact, so a
  stranger's unit that an ally shows you was still named. Only a War you have already queued may name them, as in the
  rivals table. `fight_card` takes that view, while its forecast counts the War. The web marks the teams as `strangers`
  on its projected view (`warAttackOutcome`).
- **Core's strength table names the people too:** a unit's first line is its own name, and a city's Walls line is its
  owner's ("Alpine Redoubt"). Both cards swap both. `forecastWhy.ts` looks up peoples itself, so it needs the check too.
  A line for a rule only one people has can still give them away.
- **How to find the rest:** on the web, a rival's unit named with `view.players.find(...)?.faction` skips the check;
  `factionIfMet` makes it. `ownerName` (web) and `air::owner_name` (Rust) skip it too. The route warning ("may capture it
  first") and the Peace a captured city waits for were found that way.
