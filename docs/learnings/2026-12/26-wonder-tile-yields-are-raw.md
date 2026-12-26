# A wonder tile's `lost` yields are raw: each surface applies the people's rule (2026-12-26)

`WonderPreview.lost` (`crates/core/src/view.rs`) is the tile's own yields, before the Nile or Mit'a. Shown as it is, it told
Egypt that a Forest "gives up 1 Food, 2 Production", though Egyptian tiles make no Production. The app now puts it
through `nileYields` (`app/src/resources.ts`) wherever it says what a tile gives up, as it already did for claims and
improvements. The core stays as it is on purpose: the AI's `wonder_tile_penalty` reads the same field, so changing it there
would change how the AI places wonders, which needs a paired benchmark first. Four places showed the raw figure; reading
the code found three, and the running game showed the fourth (the chosen card).
