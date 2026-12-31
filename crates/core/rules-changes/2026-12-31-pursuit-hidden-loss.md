# A pursuer’s orders do not reveal an unseen death (#4693)

When another empire kills a target out of sight, the pursuer ends its order as if the target survived unseen. The death no longer sets the saved `needs_orders` flag. A stopped pursuer keeps its destination until movement ends so a friend behind it waits instead of taking a detour that would reveal the death. The save format is unchanged.
