# A staff on the ground made the arm that holds it twitch (2026-12-31)

Sam saw the Scout stand still and move his right arm "like 6 joints". Measured from the shipped clip, his elbow opened and closed by 48 degrees and his wrist turned 36, in seven seconds. The rifles, guns and two-handed pikes gave 23 to 33 degrees; no person with something in his hand was fully steady.

There were two causes, both in `tools/art/tabletop/idle.py`:

- A held thing followed the chest by only 40 to 70%, and the elbow took up the rest. An arm that is nearly straight has to bend a lot to get only a little shorter: on the Scout, a 1% shorter reach takes about 16 degrees.
- The elbow's side was worked out again on every row from its small distance to the line between shoulder and hand. When the arm is nearly straight that distance is almost nothing, so the elbow swung round the arm.

Now the elbow turns with the arm, and the staff leans about its foot to where the arm keeps its length. The body sways as much as before. The Scout's elbow gives 3 degrees and his wrist 15. Two hands on one pike cannot both have their way, so those elbows still give up to 17, smoothly.

A tried way that failed: letting each elbow give a fixed number of degrees and then stopping it. It holds still and then jumps 15 degrees between two rows, which is the same twitch again.

`test_idle.py` now limits how far a standing elbow bends and how far it turns between two rows.
