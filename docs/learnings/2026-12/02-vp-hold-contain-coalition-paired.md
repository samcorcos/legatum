# VP-hold containment gene: more wars and alliances, no more broken holds (2026-12-02)

- `vp_hold_contain_coalition=1` against shipped Hard, 300 public and 300 held-out paired seeds at rules 84, with every seat playing the arm and with one seat playing it (`docs/sim-results/ai-quality/vp-hold-contain-coalition/`). With every seat on, rivals declared or joined war on the first VP holder about 0.48 more times per game (182 to 328, 161 to 304) and formed about 0.3 more alliances among themselves (67 to 172, 67 to 153).
- That did not break holds: cities captured from the holder during the hold were equal in both arms (51 and 51, 78 and 78), first holds broken went 41 to 45 and 68 to 68, and the first holder won 93% of games either way. The gene stays `0`.
- Declaring is not the bottleneck. The first holder already has 1.9 of its 3.7 living rivals at War with it when the hold starts. Why the extra wars take no cities in 10 turns is not measured.
- A gene that reads only a rival's active hold leaves both arms of a seed identical until the first hold; `vp_hold_ladder` records the state hash at that turn (equal in all 1,200 pairs), so the first hold can be compared like for like.
