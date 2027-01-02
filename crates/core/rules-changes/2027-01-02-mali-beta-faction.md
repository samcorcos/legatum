# 2027-01-02: Mali beta faction (#5329)

Adds `Faction::Mali` (Advanced, Beta):

- Strategic deposits in Malian land yield 0 strategic materials (`FactionRule::MaliNoExtraction`) while continuing to deplete normally.
- Each unit dug from a working Malian strategic deposit pays Gold at `market::base_price` (`Iron` 4, `Niter`/`Coal` 6, `Oil` 8, `Silicon` 10; `FactionRule::MaliDepositGold`), shown as its own Gold line outside city Gold (unaffected by city modifiers and war weariness).
- **Sankore Madrasa** (`FactionRule::MaliSankore`, replaces `University` at `Education`): +4 Science, plus +1 Science per working strategic deposit on the city's land (up to +3).
- **Mandekalu Cavalry** (`FactionRule::MaliMandekalu`, replaces `Knight` at `Chivalry`): destroying a rival unit grants Mali the strategic and manufactured materials that unit cost.
- **The Great Hajj** (`GoalRule::Hajj`, `FactionRule::MaliGoal`): for 10 consecutive turns while active in the mission's city, all Gold earned by Malian cities and deposits goes in equal shares to met rivals who can hold Gold (excluding teammates and no-Gold empires), while Mali still pays upkeep.
- Full 16-mission historical tree for Mali (`crates/core/src/missions/trees/mali.rs`, bumping `missions::EDITION`).
