# The README loops, sourced by refresh.sh: loop <name> <master> <start> <seconds> <width> <fps> <quality> [crop w:h:x:y] [pad colour]
# Every loop is 16:9 (720x405); a crop is cut at 16:9 so table rows stay even (refresh.sh still pads a taller crop if one is given a colour).
# Each stays at or under the size of the loop it replaced (sizes in the comments are the budgets, in KB).
loop loop-opening   opening   0.5  7.5 720  8 43                      # 466
loop loop-war       battle    0.2  3.8 720 10 32 1872:1053:24:14      # 725
loop loop-late-map  late-map  0.3  8.0 720 10 44                      # 1920
loop loop-era       era       0.3  2.2 720 12 78                      # 1600: the new Age takeover
loop loop-race      race      1.0  5.6 720 10 62                      # 652
loop loop-research  research  2.0  3.5 720 10 60                      # 154
loop loop-diplomacy diplomacy 2.4  3.8 720  8 50                     # 135
loop loop-factions  factions  0.4  9.6 720  6 46 1648:927:136:75             # 274: the whole picker, a native 16:9 crop (no padding)
