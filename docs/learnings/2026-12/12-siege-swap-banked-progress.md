# A part-built troop under siege is worth more than a slower swap

Date: 2026-12-12. Refs #1262.

Banked Production stays with its item, so swapping a part-built defender for another unit restarts from zero and the banked part only pays off if the city later switches back. On the public `rome-2` storm row (India's Lahore, scripted rusher from turn 20), master `f4fb738` swapped a Spearman at 38 of 80 for an Archer the emergency pass wanted as ranged relief, swapped back two turns later, and swapped again; nothing finished before the capture (64 of 64 salts, median turn 25).

The emergency pass now keeps a military unit with Production banked when it finishes no later than the best replacement. A fresh unit with nothing banked still yields to a shooter, which keeps the existing bombardment tests' intent.

Measured: the churn is gone and the Spearman finishes, but Lahore still falls in 64 of 64 salts, one turn later (median 26). Production was never enough on its own here: an 80-Production Spearman at about 13 a turn cannot beat a turn-20 strike from turn 19. The remaining fault on this row is that India's two full-health Spearmen never attack the wounded besiegers (see the issue's later comments for why the planner refuses that strike). Recorded-game gate: PASS, every pooled row flat.
