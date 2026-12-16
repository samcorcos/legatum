# 2026-12-16 · Upgrade lines follow the tech tree (#1996)

When a unit or building is the obvious step before another (Pikeman before Musketman, Bank before Stock Exchange),
the newer one's technology requires the older one's. The tree then flows in order: nothing newer arrives before what
it replaces, and an upgrade never skips a link. A test (`eras_tests::upgrade_lines_follow_the_tech_tree`) enforces it.

Why: the maintainer rejected the opposite fix (letting upgrades jump over an unresearched link). A logical tech tree
should make the prerequisite real rather than paper over the gap. Six unit links were out of order and got an edge:
Feudalism before Gunpowder, Chivalry before Metallurgy, Military Science before Combustion, Ballistics before Steel,
Steel before Heavy Ordnance, Composite Armour before Autonomous Systems. Buildings were already in order.
