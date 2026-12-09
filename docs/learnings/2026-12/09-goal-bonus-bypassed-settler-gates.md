# A goal bonus applied after the gates revived refused Settlers

Germany's Foundry-goal expansion bonus (`factory_goal_expansion_cost`, a negative cost) was subtracted from the routine Settler value with `(value - cost).max(0)` and no `value > 0` guard. When every Settler gate had refused (no free site, full pipeline, threat, siege), the value was 0 and the subtraction turned it into +750 to +3000, so a boxed-in Germany below four cities kept building Settlers it could never use (#1249).

Lesson: in `item_base_value`, a bonus that follows the gate check must be guarded by `value > 0`, like the modifiers around it. A negative "cost" that is subtracted is a bonus, and `.max(0)` does not protect a refused option.
