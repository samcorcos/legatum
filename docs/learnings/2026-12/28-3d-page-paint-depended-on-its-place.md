## 2026-12-28: Why four drawing tests differed by graphics chip

Issue 3588. The issue suspected stored ground paint read past its own page. It was something else each time.

- **A page's paint depended on where on the sheet it was painted.** Pages are painted side by side on one sheet, then copied to the store. Each texel's place on the map was blended from the page's corners, so it was rounded otherwise in another spot on the sheet, and a stroke's hard edge then fell a texel aside. Two boards paint their pages in another order. On Mesa's software chip that was up to 15 levels in the stored paint of two farms. `paint_page` now counts texels from the page's own corner, and the two boards agree to the bit.
- **The first row and column of the picture had no direction.** The contact shade takes the shorter of the steps to the two places beside a pixel. At the picture's edge one of them is nothing, and a direction made of nothing is not a number. SwiftShader drew it black, seven pixels wide. Other chips drew no shade there.
- **Rounding, once.** The gun's wheel is reckoned in two ways that should agree. On both software chips every pixel that differed was off by exactly one level. The test now counts pixels more than one level off.

**The Intel UHD 770 does not draw one board the same way twice.** Nothing changed, a few pixels on hills, mountains and wonders still move between the same two values, by up to 89 levels. So a few pixels in `unseen_land_changes_no_pixel`, `another_player_never_sees_...` or `a_game_that_grew_...` there say nothing by themselves: draw the same board again first. The cause is not known. It is not the width the driver picks for a shader, the contact shade, the shadows, or blending past a triangle's edge: with each of these off, it stayed.

**Old paint that does no harm.** A page carries the paint of known land on over the unknown land beside it, and when a hex goes out of sight some of that carried paint is not painted again. Two boards' stored pages can therefore differ by 48 levels. It lay 25 texels or more past known land, and no reading goes that far. Hidden shores leave traces of up to 4 levels there too, from one texel past the edge, under full fog.

**How it was found.** Read the stored pages back and compare them, not only the pictures. Then turn one suspect off at a time on the chip that differs. A hosted runner has both software chips: Mesa's from `mesa-vulkan-drivers`, and SwiftShader inside its Chrome (`/opt/google/chrome/vk_swiftshader_icd.json`, given as `VK_DRIVER_FILES`).
