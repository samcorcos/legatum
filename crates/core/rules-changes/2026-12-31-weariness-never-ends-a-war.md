# War weariness never ends a war

War weariness no longer brings Peace (#4606). A war ends by a signed or imposed Peace or a side's fall. Weariness counts up to 150 instead of 100, so it takes up to three quarters of city Gold, and it raises the Inca army's Food upkeep by the same percent. Having every city occupied no longer sets it to its most.

`Event::WarWearied` is now `{ team, enemy, total }`, told to `team` as its weariness passes 50, 100 and 150. Gone: `WarToll::countdown`, `Event::WarSettled::forced`, `Weariness::overrun`, `WarFront::{ends_turn, due_turn, waits, at_deadline}` and `ClaimView::{kept, waived}`. A save made during a countdown loads and its war goes on.
