## 2026-12-30: One recovery curve does not fit every unit's strike

- Stretching the last half of a strike clip over a longer wait looks right only if the weapon is still moving at the end of the clip. A Spearman's is home at about 60% of the
  way and he then stands frozen for a quarter second. An Arquebusier's moves to the end, and the curve that helps the Spearman makes his snap.
- It depends on the figure too: the Celtic Phalangite, the Byzantine Pikeman and the Barbarian Spearman were home early until 2026-12-31, when their strikes began to end in a natural
  rest (#4436). Their weapons now come back until the end, and the same stretch would have turned them by up to 32° in one film frame. When a strike changes, check `homeEarly`
  again. `app/src/map/recovery.test.ts` measures every winner on the packs: none may stand still, and none on that list may turn his weapon by 15° or more in a thirtieth of a second.
  A weapon off the list that stands still belongs on it; one on it that snaps does not.
