# 2026-12-21: Why a queued fight could still pass unseen (#2241)

The engagement queue gave every fight of yours a beat, yet a playtest still missed a musket hit and a captured city. Two causes:

- **The beat and the camera started together.** The glide to an off-screen fight takes 380 ms (`queueCamera.ts::GLIDE_MS`), but a musket shot lands within about 0.2 s, and a hit that kills nothing held the stage for only 0.6 s. The blow landed while the map was still moving. Each beat now opens with a quiet lead (`combatFx.ts::BEAT_LEAD_MS`, 400 ms) that is never shorter than the glide.
- **The alarm plate covered the queue.** Losing a city or a war declared on you raises a full-screen plate, and only the story cards and the Losses card waited for the queue. The capture played under "Lugano has fallen". `alarmFlow.ts::useAlarmQueue` now waits with them, on desktop and phone.

Anything that waits for the queue can be lost if the turn ends first, because a new turn replaces the report. End turn while an alarm waits therefore skips the fights and brings the plate up (`store.ts::toggleReady`).
