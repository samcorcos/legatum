# A blur of flat sea and land was a fifth of opening the 3D map on a new game

Follows `30-mac-ci-time-is-3d-test-work.md` (#4392, #4426). All timings are on one Mac with the processor slowed four times.

**What was slow.** Before the 3D map can shape its land, `shoreField.ts` blurs the whole map twice to find the shores (`noise.ts::blurField`). Most of a map is all land or all sea for further than the blur reaches, so nearly every sample added up the same numbers again. A stretch of one value is now worked out once. The 2D map finds its coast with the same function.

**What it saves.** A new game opens in 3D about 22% faster (6 pairs of openings, each 19% to 27% faster; 1.9 to 1.5 seconds). A turn-203 game opens about 6% faster (6 pairs, from no change to 14%; 5.9 to 5.5 seconds). That includes two small changes in the renderer: slopes are worked out a row at a time, and a town's map of trodden ground skips houses that cannot be the nearest.

**Same picture.** The blur matches the old one bit for bit on 60 fields, and `coastField.test.ts` keeps that check. Heights, rock and slopes match on 18 random maps between the old and new WASM builds, and 10 million places on town maps match in a native build.

**Drawing in 2D while 3D opens is not worth cutting.**

- Until the first 3D picture, `MapCanvas` redraws the whole 2D map in every frame, even when nothing on it changed. In a profile that looks like 0.9 of 5.8 seconds.
- Leaving out the redraws that change nothing skipped 75 of 108 with map animations off, and saved no time. We did not find out why.
- With animations on, water, smoke and the selection ring move in nearly every frame, so almost none can be left out.
- Redrawing only as often as the 2D map does by itself saved nothing clear either, and would make that motion less smooth. That would be Sam's decision, but there is no gain to offer him.

**Tried in the mountains, and removed.** Keeping the corners of the noise between neighbouring samples, and ruling out far crests before working out their distance, both gave the same land and no gain. The noise is cheap to work out; the checks cost as much as they save.

**On a busy machine, compare best times.** Single runs of one build differed by more than half here. The least of 14 alternating runs told builds apart that differ by 3%.

**No saving was seen on hosted Macs.** The gains above were measured on one local Mac. The prediction was about 20 seconds off each `map-3d` job, on top of 20 from #4466. In the last 30 passing jobs before #4466 and the first 30 after #4494, the median test step went from 343.5 to 352.5 seconds in job 1 and from 338.5 to 369 in job 2. Other changes merged in between, so this doesn't show that the two made the jobs slower. Judge a change to these jobs on hosted runs, not on local timings.

**Undo it if** any shore, river or slope is drawn differently. The code stays, because it opens the map faster locally with the same output.
