## 2026-12-29: 3D units: a branch that nobody takes can still cost every corner

- Wheels, tracks and resting belts went into the one vertex program that bends every unit. A soldier never takes those branches, yet each of his corners got slower: the same
  triangles cost up to 45% more in the sun's pass. On Intel the program had grown to 3,512 instructions around a loop the compiler no longer unrolled, with 122 spills and 250 fills of
  registers. Without those branches it is 699 instructions, no loop and no spills.
- So a pack that needs none of them has its own entry, `bending_simply`, chosen once as the pack arrives (`Moves::simple` in `models.rs`). A new kind of moving part belongs in the full
  entry, and `every_pack_bends_the_way_its_parts_need` lists the packs that take it.
- Ask the driver before timing anything. With Mesa on Intel, `INTEL_DEBUG=vs MESA_SHADER_CACHE_DISABLE=true` prints instructions, loops, spills and fills for every vertex program, on any test
  that opens a board. It takes seconds and doesn't care how busy the machine is.
- The sun's pass has no fragment shader, so a rise there at equal triangles is the vertex program's.
- The lean (`leant`) was the other suspect. Putting its old one-line form back saved nothing more.
- The last bytes of `Stand::blend` mean two things: how a pack stands, or on a gun without a gait its wheels' rows. That gun does have a rest weight as it sets off and arrives, so a shader that
  takes the one for the other blends its crew into the shot or the fall. No shipped gun lacks a gait any more, so only an old pack or `an_old_gun_sets_off_and_arrives_in_pose_zero` shows it.
