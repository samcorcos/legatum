## 2026-12-31: When a rule leaves Beta, search for the old rule's words, not only the files the change touched

- Limited wars became standard (#4169) with the Guide, the attack forecast and the "next point" card already right. The capture card, the turn report, the city panel, the capital star and the Score ledger still gave the old rule: output after 6 turns, and a VP for holding a capital (#4547).
- Each of those lines was true for a game without the Beta, so nothing failed. Their tests used cities with no occupier and kept passing.
- Before making a Beta rule standard, search the app and `crates/client` for the player-facing words of the rule it replaces ("resist", "while you hold it"), and test each line with the new state.
