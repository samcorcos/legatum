# City map sprites

Painted isometric city miniatures for the strategic map (`map/cityArt.ts`), keyed by `<era>-<tier>` (`hamlet`, `town`, `city`, `metropolis`) plus era wall rings (`<era>-walls`) and zoomed-out marks (`marks/<tier>-mark`). Each sprite ships as a 512 px transparent master with 128 px and 64 px derivatives (`-128.png`, `-64.png`).

## Painted city variants (`-v2`, `-v3`)

To give neighbouring cities of the same `(era, tier)` distinct architectural identities without losing shadow, courtyard, or wall-ring cohesion (issue #806), larger tiers (`town`, `city`, `metropolis`) support numbered painted variants (`<era>-<tier>-v2`, `<era>-<tier>-v3`, ...) chosen deterministically by `city.id` in `map/cityArt.ts` (`cityStem`). Variants inherit their base sprite's `cityScale.json` entry via `baseCityStem` so they share the same scale key and bottom alignment inside Walls and Alpine Redoubts.

- **Batch 1 (`ancient`, `classical`, `medieval`, `renaissance` × `town`, `city`, `metropolis`):** 24 painted variants (`-v2` and `-v3`, 3 total layouts per tier) generated from the corresponding base sprite reference on a `#FF00FF` chroma-key backdrop, keyed with border flood-fill + fringe despill, and aligned to each base sprite's ground-oval width and bottom edge on a 512×512 transparent canvas (PR #812).
- **Batch 2 (`industrial`, `modern`, `future` × `town`, `city`, `metropolis`):** 18 painted variants (`-v2` and `-v3`, 3 total layouts per tier) generated with Gemini image generation from each era/tier's base sprite reference on `#FF00FF` using the same chroma-key, despill, and bottom-aligned 512×512 canvas pipeline (PR #813, issue #806). Four tall variants (`industrial-city-v2`, `modern-city-v2`, `modern-metropolis-v2`, `future-metropolis-v2`) were uniformly scaled and slightly inset horizontally (preserving bottom alignment) so their tallest roofs clear the city banner.
- **Eras/tiers without variants** (such as `hamlet`, `machine`, and `contemporary`) fall back automatically to the base `<era>-<tier>` sprite.


## Medieval wall-ring prototype

Medieval towns, cities and metropolises use `medieval-walls-town`, `medieval-walls-city` and `medieval-walls-metropolis` in the same 512 px frame, with 128 px and 64 px derivatives. Towns have lower curtain walls, slimmer towers and a simple front gate. Cities and metropolises have more wall bays around a larger, transparent court. Hamlets use the original compact ring. Other eras, specialized ring art and construction footings retain their existing sprites when a size-specific variant is absent.

The prototype reuses the established ring centre, ground registration, front/back split and width cap. See `medieval-walls-size-prototype.prompt.txt` for the artwork prompts and asset preparation.
