# The fall of Constantinople scatters its cities (#4123)

- When an enemy holds Byzantium's capital once all units have moved, it keeps the capital and every army keeps the
  Byzantine cities it already holds. Every other Byzantine city becomes a barbarian camp and sends one raid of three
  at the captor. Byzantium is out of the game that turn. Before this, the captor took every Byzantine city.
- `CapitalFell::cities` lists the towns that were lost, and `camps` says whether camps stand there. `CapitalFallView`
  gains `towns`, `unseen` and `camps`. `WarSettled` gains `fallen`, and `CityRazed` gains `legal` in the full log.
- One team is credited for each eliminated empire, for every people (`event_visibility::final_blow`).
- The save shape is unchanged. Full rule: `.claude/skills/legatum-rules/references/factions.md`.
