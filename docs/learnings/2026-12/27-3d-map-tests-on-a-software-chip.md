# The 3D map's Rust tests on a hosted runner

Measured for #3421 in PR #3599, on 4-core hosted runners.

- **Green can mean nothing ran.** Hosted Linux runners have no Vulkan driver. All 191 library and board tests "pass" there in 10 seconds, but 38 of them printed `skipped: no graphics here`. `tools/ci/render_3d_tests.sh` fails on any such line.
- **Mesa's software chip runs all 38** (`mesa-vulkan-drivers`, about 25 seconds to install), but the whole set takes 12 minutes on x86 and 16 on arm64. So the `render-3d` job leaves out, by name, the tests that take one to seven minutes each. Run those yourself when you change what they check. `unseen_land_changes_no_pixel` (83 seconds alone) has a runner of its own.
- **Software chips drew a few pixels differently, and not all the same ones.** Three tests failed on x86 Mesa and a fourth only on SwiftShader. Nearly all of it was ours, not the chips': `28-3d-page-paint-depended-on-its-place.md` (#3588). Name the chip when you report a failure.
