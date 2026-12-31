## Check what a Settler can still see after leaving a rejected site (#4564)

In seed 7103 Egypt 114 rejected a site because a visible border suggested a hidden city. One move away, the remembered border check ruled out all five possible centers because they were explored. In seed 7104 Inca 98 left a site near a Spearman and chose it again as soon as the Spearman left sight. The escort kept the same orders in both cases.

Compare the site checks on both turns. The city spacing mask still excludes sites near real cities. Recent sightings expire or clear when the tile comes back into view. Neither case needs a list of rejected sites.

The [experiment](https://github.com/samcorcos/legatum/issues/4564#issuecomment-8244716557) did not ship. Choose a tolerance for noisy measures before running the comparison and keep it after seeing the results.
