# The README loops, read by refresh.sh: loop <name> <clip> <start> <seconds> <width> <crf> [still at] [crossfade]
# Full-width ones are 1920x1080 and half-width ones 1280x720, all at 60 fps; at most about 4 MB each and 26 MB together.
# Each start leaves out the second that every clip has to spare at its front.
ages loop-ages      0.5 1.9 0.5 1920 36 growth-a growth-b growth-c growth-d
loop loop-land      land      1.0 7.0 1920 36 3.0 1.0
loop loop-opening   opening   0.6 8.6 1920 36 8.0
loop loop-battle    battle    0.9 5.6 1920 41 1.2 0.4
loop loop-siege     siege     4.3 4.9 1920 36 2.4 0.4
loop loop-world     world     0.8 7.7 1920 41 6.0 0.5
loop loop-era       era       0.3 6.2 1920 34 4.5
loop loop-race      race      0.3 6.1 1280 34 5.0
loop loop-research  research  0.3 5.3 1280 34 4.5
loop loop-diplomacy diplomacy 0.3 6.7 1280 34 5.5
loop loop-factions  factions  0.3 8.7 1280 36 0.7
loop loop-city      city      0.5 5.7 1280 34 4.0
loop loop-forecast  forecast  1.9 7.1 1280 34 1.1
