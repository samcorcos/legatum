# 2026-12-27: one `nowrap` note kept the forecast from going narrow

At 1000x600 the hover forecast tries a narrow shape when it would cover the selected unit's card, and drops it if
anything is cut off. A field of 18 camera positions per case still showed over half of the unit's card covered
(56% for a whole fight at an unwalled city). The narrow shape was not too tall: the garrison's note ("−31 health,
4 of it from the hit that emptied the city") could not wrap and ran 30 to 60 px past the edge, so the whole shape
was refused. The Swiss whole fight failed differently, 15 px too tall at 300 px and fine at 320 px.

- When a fallback layout is "used only if nothing is cut", log why it was refused before changing the placement maths.
- Measure across camera positions: the fixed-camera e2e tests all passed while these positions were bad.

Also: `BattleForecast::sack_gold` comes only with a melee forecast. Anything that must say "sack" for a ranged aim
pooled with a queued melee attack has to test the captor itself (#2131).
