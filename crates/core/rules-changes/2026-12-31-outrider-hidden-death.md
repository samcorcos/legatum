# A horse that dies out of sight gives no extra order prompt (#4687)

When a distant horse escapes a melee attacker’s sight, its unseen death no longer sets the attacker’s saved `needs_orders` flag. The order ends just as it does when the horse survives. The save format is unchanged.
