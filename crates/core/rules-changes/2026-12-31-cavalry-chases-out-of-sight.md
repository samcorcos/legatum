# Cavalry chases a target out of sight (#4642)

A horse-mounted unit (Horseman to Cavalry) ordered onto a unit keeps after it when it leaves sight. It attacks if it catches the target, and otherwise ends as near as its moves take it. If the target enters a city, the horse stops beside the city and does not attack, even at 0 HP. Other melee units still stop when they lose sight. New `PursuitOutcome::ChasedOutOfSight`. Save shape is unchanged.
