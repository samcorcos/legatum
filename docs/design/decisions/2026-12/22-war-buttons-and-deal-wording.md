# A button that queues War says War; deal text treats peoples as plural

**Date:** 2026-12-22 (from the UI review of PR #2389, native diplomacy deals)

**Decision.**
- **Coalition button:** when a move declares War, the button reads "Declare War and join". "Join the coalition" is only for the pledge with no War, when there is nobody to ally with. This holds on the web and in the iPhone app, which carry the same constant (`DECLARE_AND_JOIN` in `rivalWin.ts` and `coalition.rs`).
- **Deal text:** peoples are plural subjects, for example "The Mongols want more." and "Deal with the Mongols".
- **Gold terms:** Gold terms, prices and forecasts appear only when both sides use Gold. Otherwise the answer says why, as in "They want Gold for these terms, but you can't give Gold to the Inca." (Not "only for Gold": a resource you give can lower their price.)

**Why.**
- A call to action must say what it queues, and this button declares War.
- Mongols, Spartans and Swiss are peoples, so "Mongols wants" is wrong.
- A Gold term the Inca can neither pay nor receive is a false offer.
