# Splitting crowded tech cards into more techs (rules 104)

2026-12-06, rules 104.

Three tech cards held four or five rows (Machinery, Iron Working, Railways) because a wonder, a unit
and several economy lines shared one of five slots per era. The card rule is now: one headline (a
unit, building or wonder), at most three rows. Four new technologies took existing unlocks, nothing
new was invented: Horsemanship (Cataphract), Guilds (Grand Canal, Workshops +1 Production), Steam
Power (Suez Canal, Mines on a resource +1 Production), Assembly Line (Ford Plant, Factories +2
Production). 49 technologies.

- A fifth split (a Future technology holding Fab 18 and the Silicon reveal) was dropped:
  `eras_tests::no_world_wonder_shares_a_resource_reveal` forbids a wonder on a reveal technology,
  and the Future cards already fit the three-row rule.
- A new technology changes more than the table. A recorded position that lacks it reads as an
  earlier era (`current_era` is the first era with an unknown technology) and loses the unlocks
  that moved. `eras::grant_split_techs` carries a pre-104 state across (tooling reads and tests
  only); checked-in current-rule fixtures and scenario states were migrated the same way, not just
  given the new version number.
- A recorded `PlayerView` keeps its old research options. A test that validates a planner's orders
  from such a view against the migrated state must leave the research order out.
- Horsemanship is not in the AI's urgent-defence list (`research::is_military_tech`): under threat
  it outbid Mathematics, the spear-line technology the defence wants. It is urgent only for the
  Mongol horse push, like Iron Working.
- Pace (88-game all-factions census, Hard, seed 91001, current master against the branch): median
  game 255 to 264 turns, Medieval entry 78 to 86, Machine Age entry 200 to 211. The estimate made
  before the build, by lengthening each affected era by one technology at its normal price, said
  254 to 262. Faction win rates at 64 seats each are noise; the balance check needs about 2,000.
- Moving a wonder to its own technology exposed a hidden gap: Egypt researched Replaceable Parts for
  Trench Infantry, so nobody noticed it can never build the Ford Plant (it needs a Factory). Alone
  on Assembly Line the wonder was Egypt's only "benefit". A wonder now counts as a benefit only if
  the faction can build the building it needs (`data::wonder_within_reach`), so Egypt skips
  Assembly Line.
- The tree keeps five rows. A sixth technology of an era sits in the next column beside the
  same-era technology it needs (`techTreeLayout`), so give a new technology a same-era
  prerequisite where history allows. "Sixth" is by the era's order, not by how many a people
  sees: counted the other way, a people that skips one technology gets the card on the bottom row.
- Chivalry now needs Horsemanship (it upgrades the Cataphract), not Iron Working. A prerequisite
  change alone moves the AI's queue order, so it needs the same re-pin as a rules change.
- The property fuzz's "legal" order generator let a Settler found on a natural wonder's tile; no
  seed had reached one until the tree change moved the games. The generator now applies the rule.
