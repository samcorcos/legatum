# The 3D map's Rust tests on a hosted runner

Measured for #3421 in PR #3599, on 4-core hosted runners.

- **Green can mean nothing ran.** Hosted Linux runners have no Vulkan driver. All 191 library and board tests "pass" there in 10 seconds, but 38 of them printed `skipped: no graphics here`. `tools/ci/render_3d_tests.sh` fails on any such line.
- **Mesa's software chip runs all 38** (`mesa-vulkan-drivers`, about 25 seconds to install), but the whole set takes 12 minutes on x86 and 16 on arm64. So the `render-3d` job leaves out, by name, the tests that take one to seven minutes each. Run those yourself when you change what they check. `unseen_land_changes_no_pixel` (83 seconds alone) has a runner of its own.
- **Software chips draw a few pixels differently, and not all the same ones.** On x86 Mesa three tests fail: `a_game_that_grew_...`, `a_gun_keeps_its_wheel_angle_through_a_shot` (24 pixels) and `farms_join_over_a_shared_edge` (36 pixels). `a_wood_shows_the_marks_on_its_ground` passes there and fails on SwiftShader. Name the chip when you report a failure (#3588).
