## 2026-12-29: Make a 3D figure's coarser copies lighter by first dropping what nobody sees (Refs #3745)

- **About a tenth of the Barbarian Spearman's middle copy was never seen**: 248 of 2,373 triangles, in 13 poses from 24 sides. It was the face
  under the hood, shins inside boots, the top of the pelt's lining, and the inner lip of the belt. To find such parts, sample each triangle, keep a
  depth picture for every pose and side, and count the samples that show.
- **Then drop steps smaller than a pixel**: the shield's rim profile, the thickness of cheek plates, a brim's underside, a straight shaft's middle
  ring. Columns and rows that make the outline stay.
- **The middle copy is drawn from 1.6 to 3.4 screen pixels a map unit, and the far copy casts its shadow.** So the far copy counts twice: far out, and
  under every unit at normal zoom.
- **Measure the outline against the near copy, old and new.** Over 80 views at the largest size each copy is drawn, the middle copies went from 2.7% to
  3.1% (Barbarian Spearman) and 3.1% to 3.4% (Phalangite) of pixels that differ, and the far ones by 0.3 points.
- **Shared makers take the lighter choice as an option.** `spears.py` dresses five units, so the other three rebuild to the same shapes.
