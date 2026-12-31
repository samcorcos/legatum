# 2026-12-21: Alarms wait for your fights, and each fight opens with a short lead (#2241)

**Decision.** Two follow-ups to the engagement queue (`16-engagement-queue.md`):
- Each beat opens with 0.4 s in which the strip names the fight and the camera reaches it; the first blow lands after that. The 0.6 s floor and 2.5 s cap apply to the fight after its lead. The leads count toward the 8 s budget.
- The turn's full-screen alarms (a city lost, a war declared, a treaty broken, a rival near or holding victory) wait for the queue, as the story cards and the Losses card already do. Skip, or a map click, brings the alarm up at once. End turn while one waits also brings it up instead of ending the turn, so no alarm is lost.

With map animations off or reduced motion there is no queue, so alarms come up at once, as before.

**Why.** A playtest report (#2241) said a hit on a unit went unseen and it was unclear how a city was lost. The recording is not in the repo; from the code and a rebuilt turn, a blow could land during the camera's glide, and a city's fight could play under the "has fallen" plate. Seeing the fight first, then its meaning, follows the queue's own rule that combat never resolves unseen. The cost is at most 0.4 s a fight, and planning stays open throughout (Pillars 3 and 7).

**Later.** `31-after-turn-order.md` sets where first contact, the promotion window, your own War declaration and the big sounds come in this order.
