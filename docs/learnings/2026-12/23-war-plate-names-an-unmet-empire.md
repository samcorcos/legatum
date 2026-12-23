# The War plate named an empire you hadn't met

Date: 2026-12-23
Issue: #2805.

- **Cause:** War needs no contact, and a city in the fog offers it. The plate used `empireTitle`, which never checks contact. It showed the name, portrait, quote and army row.
- **Music gives a people away too.** `store.meetingPeople` plays the other empire's music while a plate is up. Leave it unset for an empire not met yet.
- **`diplomacyTerms.ts::names` now checks contact,** so every line about wars and allies does. At the start of a sentence use `leadNames`.
- **Two unmet empires share a name.** Key lists by team, not by name.
