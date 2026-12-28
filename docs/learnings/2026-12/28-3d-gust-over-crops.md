## 2026-12-28: The wind on the 3D map's fields

- **The fields' paint is stored, so a gust cannot be painted there.** `in_the_wind` (`crops.wgsl`) adds it in each frame, where the ground is lit.
- **Do not work a plot out again in a frame.** The first version did, with the painter's own search of nine plots. On a screen full of farms, at normal zoom and 2880x1800 on an Intel UHD 770, that took 15 to 20% longer a frame, and leaving early where no gust was did not help.
- **Do not read a crop back out of its colour either.** The second version did. It fits every crop on its own, but `farmed` mixes a green into a watered plot, and whether a plot is watered goes by the plot's middle and not by the hex of the pixel. A plot across the line between a plain farm and a watered one was read two ways, so the gust ended at the hex's edge.
- **Let the painter store what it knows.** `farmed` gives each plot's share of the gust, and it is stored in the low part of the paint's last number, which tells water and is free on a farm (`sow`, `sown`, `wet_of`). `a_plot_takes_the_gust_whole_across_a_shared_edge` checks ripe and ploughed plots across such a line.
- **Add light, do not multiply it.** Multiplying the paint makes a yellow field yellower. Adding the same amount to red, green and blue makes it paler and no more colourful, and `a_gust_crosses_the_crops_only_in_sight` checks that.
- **Judge it on a difference picture as well as a film.** Frame less first frame, times four, shows at once whether hedges, roads, yards and remembered land stay out of it.
