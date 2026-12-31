# A triangle that starts as a point took its paint from the wrong side of thin cloth

Halfway through a blow, the finished Settler showed up to 133 odd pixels for one frame: cream marks on the red cape at the back of his neck.
That is the colour of the hood, which lies right against the cape there.

- **Cause:** `grow.py` starts some triangles as a point, and gave that point the look of the nearest place on the other model. On thin
  cloth the nearest place is often on the other side. All other corners already chose by side and by bone.
- **Fix:** such a point now chooses the same way, by the direction its triangles look and the bone they hang on. The worst frame fell from
  133 odd pixels to 31 (the test allows 80). `test_grow.py` has the smallest case of it.
- **A finer pack written before this has to be written again** if its unit has cloth in layers. The Spearman passes with and without it.

Refs #4543.
