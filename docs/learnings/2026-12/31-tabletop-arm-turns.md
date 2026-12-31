# Check rotations between adjacent poses

A hand can flip while its wrist follows a smooth path. Blending from a fixed rest to a moving attack target chooses the shortest rotation separately at each row. When the target crosses half a turn, the next row can take the opposite direction.

For a free hand, aim at the hand orientation where the transition meets the original clip and keep the moving wrist position. Measure each arm bone’s turn between consecutive rows, including the seam of a loop. The largest movement of any joint in the whole clip can hide an elbow flip if a different joint already moves faster.
