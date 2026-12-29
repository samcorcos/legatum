# 3D: a long weapon falls over the hand that holds it (Refs #3745)

The Pikeman's pike rose from 53 to 62 degrees as he was struck, then stood at 40 to 50 while both hands left it, and came down only after 0.41 of the fall. It looked weightless. A rate limit wouldn't have caught it: nothing moved fast.

- **Ask what holds it at every moment.** Its balance point lies ahead of both hands, so once the front hand opens it can only tip forward over the rear one. The keys now say that: the front hand opens, the point drops at a growing rate while the rear hand keeps its grip, the point strikes, and then the rear hand opens and the butt drops.
- **A hand that stays closed has to stay in reach.** His chest falls back about 11 units, so a pike left where it stood pulls the arm out of its length (`pike_figure.py` refuses it). He drags the pike back with him.
- **A hand that lets go has to get clear.** At rest the shaft lay 1.8 units off the grip, inside the closed fist, and at a height of 4 beyond the edge of the stone. It now rolls 3.5 clear and lies on the ground.
- **A hand that lets go keeps its turn.** The free pose lay 150 degrees from the grip, and the hand flipped over by 49 degrees in one row. Set `turn_r` from the last row that holds.
- **Check:** elevation, balance point and the gap from palm to shaft in each row, and `shafts.py`'s crossings for the whole clip. Bends seen from one heading mislead: a pike that points away from the camera looks upright at any angle.
