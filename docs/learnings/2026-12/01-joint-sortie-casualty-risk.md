# Joint sorties can improve the damage exchange and still lose defenders

In a synthetic follow-up to [#482](https://github.com/samcorcos/legatum/issues/482), we compared Hard AI, holding, and a joint melee sortie against a visible Mongol ranged screen. Both Rules 76 (`1ebe9628`) and Rules 77 (`23a73f08`) produced identical results across 192 one-turn resolutions per version.

The test used a 14×12 grassland map at turn 60 with map seed 1703, full-health capitals, and technologies from the first three eras. Byzantium had a Horseman at its capital `(6,4)` and two Spearmen at `(5,4)` and `(5,5)`. Three Keshigs at `(4,5)`, `(3,5)`, and `(4,6)` fired at `(5,4)` in every run. Hard received only Byzantium’s player view. The Hold and joint-sortie policies replaced only the two Spearmen’s orders, with both moving to `(4,5)` in the joint case. Each policy used the same 32 dice seeds (`9001 + 7919 × salt`, with `salt` from 0 to 31). Every order set passed validation. The capital remained at 200 HP throughout.

| Starting Spearman HP | Hard and Hold | Joint sortie |
|---|---|---|
| 100 each | Zero defender deaths | Mean net HP exchange improves by 8.78, but a defender dies in 15 of 32 runs |
| 25 each | One defender dies in every run | Both defenders die in every run. Mean net HP exchange worsens by 5.53 |

Hard held the healthy units and ordered the wounded units to retreat. The fixed volley still killed the nearer wounded unit that turn, so the retreat produced the same measured losses as Hold. No enemy unit died under any policy. The test holds the opposing orders fixed and covers a single turn. Harrying was present in Rules 77 and never triggered in this ranged setup.

For a follow-up, inspect how the existing focus-fire pass values a joint sortie. Compare casualties and danger to the garrison alongside net damage, and add imminent-capture and adapting-opponent cases before changing Hard’s policy.
