# Mixing two poses of a man (2026-12-31)

`tools/art/tabletop/rests/throwers.py` leads six men from a new resting pose into the old blow (Refs #4436). What went wrong on the way:

- **Mix places and angles, not matrices.** Take a pose apart into where hips, hands and feet are and let the limbs follow. Keep the twist of an
  arm or leg bone as one angle about the bone. Kept as a turn in space and mixed, it points beside the bone, and the joint opens a little.
  `idle.joints` finds that.
- **A thing that is thrown has no size for a while.** Its rows can't be mixed: the Peltast's next javelin came back 10 % of the blow too early.
  Let it follow the hand until it is whole again.
- **An overarm grip is the wrong way round for a spear that stands on the ground,** and 14 units of shaft below the hand are too short for it.
  Hand and shaft are two bones, so the hand can turn and slide on the shaft within the first fifth of the blow.
- **A script that mixes rows must not read rows it has written.** It takes them from a fixed commit, and only the rows it never touches
  from the pack. Then a second run changes nothing.
- **A man who is hit must not lift his weapon first.** The old falls start from the raised weapon, so leading a low resting hold into them raised
  it overhead and then dropped it. The hand now opens early and the weapon goes straight from rest to where it ends up.
- **Test the 3D board with `--features landscape`.** Without it `cargo test -p legatum-render --lib board::` passes with no test run.
  `tools/ci/render_3d_tests.sh` has the right command.
- **Mix an elbow as an angle round the arm.** Mixing the direction it points in lets the arm pass through that direction, and the elbow flips
  97° in one row. Where the two poses are half a turn apart, fix the side for the whole clip: choosing it row by row flips it elsewhere.
- **Run `shafts.look` on every pack with a shaft or club, half rows too.** Pictures at every 5 % missed a spear through a chest and through forearms.
- A long weapon that rests on the body also sways with it in the standing clip, and its far end goes farthest. The Barbarian Spearman's point went 3.8 map units, over the 3.4 that
  `feet_stay_planted_and_hands_keep_their_hold_through_a_clip` allows. Let the weapon take a smaller share of the chest's turn in the same moment. A share that comes a row late
  drifted enough to touch his head as a fall began. Only the Rust test finds this: run the `board::idle` tests after changing a resting pose.
