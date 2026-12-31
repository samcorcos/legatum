# The fall of Constantinople scatters its cities (#4123)

- When an enemy holds Byzantium's capital once all units have moved, it keeps the capital and every army keeps the
  Byzantine cities it already holds. Every other Byzantine city becomes a barbarian camp and raids the
  captor. Byzantium is out of the game that turn. Before this, the captor took every Byzantine city.
- Each such camp starts with plunder for one raider of the day per population of the town, and raids the captor
  for up to 36 turns. `Raid::foe` names the captor.
- The cities kept cost the conquest points a Peace would. `CapitalFallView::conquests` and `joiners` tell the attacker,
  and `others` says that cities it has not seen may put more teams in reach.
- `CapitalFell::cities` lists the towns that were lost, and `camps` says whether camps stand there. `CapitalFallView`
  gains `towns`, `unseen` and `camps`. `WarSettled` gains `fallen`, and `CityRazed` gains `legal` in the full log.
- One team is credited for each eliminated empire, for every people (`event_visibility::final_blow`).
- `Raid::foe` is omitted when empty, so older saves read the same.
  Full rule: `.claude/skills/legatum-rules/references/factions.md`.
