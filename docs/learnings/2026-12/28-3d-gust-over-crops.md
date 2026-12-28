## 2026-12-28: The wind on the 3D map's fields

- **The fields' paint is stored, so a gust cannot be painted there.** `in_the_wind` (`crops.wgsl`) finds the plot again in each frame, where the ground is lit, with the painter's own `plot_at`. That search is the whole cost, so it runs only on farms in sight, and not between two gusts.
- **Add light, do not multiply it.** Multiplying the paint makes a yellow field yellower. Adding the same amount to red, green and blue makes it paler and no more colourful, and `a_gust_crosses_the_crops_only_in_sight` checks that.
- **Ploughed plots are known by their row width** (over 2 in `CROPS`) and ripe ones by more red than green. A new crop colour has to keep to that.
- **Judge it on a difference picture as well as a film.** Frame less first frame, times four, shows at once whether hedges, roads, yards and remembered land stay out of it.
