# On the 3D map a fallen piece goes under (2026-12-27)

**Since 2026-12-30 only boats and siege gear go under; every other piece fades where it lies (`30-3d-the-fallen-lie-and-fade.md`).**

**Decision (3D art director, issue 3484).** A lost piece used to shrink to nothing where it lay, like a toy. Now it keeps its size and sinks
into the ground, and a boat into the sea. It goes slowly at first, so that a man is seen to lie there and a boat to heel, then faster, and is
gone in the same time as before. Its stone base goes with it. The code is `Pose::sunk` in `crates/render/src/board.rs`.

**Dark smoke means something burst or was lost.** The smoke of an attacking tank is pale now: beside the struck piece a dark cloud looked like
a small loss.

**From far away** a loss is a pale puff a little larger than that of a blow, so that the eye finds it. A machine keeps a dark column over it, and
a boat its spray. The shot itself stays a small dot of one size at every distance.

**Replaced in part (2026-12-31)** by `31-3d-rings-of-light.md`: the stone base went, and a ring of light took over.
