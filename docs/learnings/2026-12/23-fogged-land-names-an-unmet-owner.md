# Fogged land can belong to an empire you haven't met

Date: 2026-12-23
Issue: #2792.

- **Cause:** explored land keeps showing its current owner after it goes out of sight. An empire that settles there later appears on the tile card and city card before first contact. An ally's sight can also show you a unit of an empire you haven't met: it introduces nobody (`visibility.rs::contact_pairs`).
- **The name isn't the only giveaway.** A faction's own building names ("Alpine Redoubt"), seal, colour and landmark painting say who it is too.
- **Someone who only watches:** `unseated(view)` sets the team to nobody, so `unmetTeam` would count every empire as unmet. Check `isUnseated` first, or use the original view.
- **Test fixtures:** a new game has met nobody, so a test that renames a rival must also add its team to `view.diplomacy.met`.
