# The mesh and pose zero can differ

A unit's mesh stores the coordinates used to build its skeleton. Pose zero places the figure on the board between orders. Fit joints in mesh coordinates, carry them into pose zero, then solve the idle there. Compose each idle movement with pose zero before writing it. A hand and a weapon can have different matrices at rest, so compare how each moves from its own starting matrix.

The legacy treadmill walk blends each leg back to its original mesh position while it bears weight. Changing that target to a new standing position moves the leg away from the walking hip. Packs with an explicit gait keep their own planting rules.
