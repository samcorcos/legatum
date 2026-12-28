## 2026-12-28: The wind on the 3D map's fields

- **The fields' paint is stored, so a gust cannot be painted there.** `in_the_wind` (`crops.wgsl`) adds it in each frame, where the ground is lit.
- **Do not work a plot out again in a frame.** The first version did, with the painter's own search of nine plots. On a screen full of farms, at normal zoom and 2880x1800 on an Intel UHD 770, that took 15 to 20% longer a frame, and leaving early where no gust was did not help.
- **The stored paint tells the crop.** Rows only make a crop lighter or darker, so green over red and blue over red stay the same along it. They separate ripe, green and ploughed plots, banks, ditches, roads and yards. A new crop colour has to keep to the bounds in `crop_of`.
- **Add light, do not multiply it.** Multiplying the paint makes a yellow field yellower. Adding the same amount to red, green and blue makes it paler and no more colourful, and `a_gust_crosses_the_crops_only_in_sight` checks that.
- **Judge it on a difference picture as well as a film.** Frame less first frame, times four, shows at once whether hedges, roads, yards and remembered land stay out of it.
