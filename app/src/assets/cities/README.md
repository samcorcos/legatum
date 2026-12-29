# City map sprites

Painted isometric city miniatures for the strategic map (`map/cityArt.ts`), keyed by `<era>-<tier>` (`hamlet`, `town`, `city`, `metropolis`) plus era wall rings (`<era>-walls`) and zoomed-out marks (`marks/<tier>-mark`). Each sprite ships as a 512 px transparent master with 128 px and 64 px derivatives (`-128.png`, `-64.png`).

## Painted city variants (`-v2`, `-v3`)

To give neighbouring cities of the same `(era, tier)` distinct architectural identities without losing shadow, courtyard, or wall-ring cohesion (issue #806), larger tiers (`town`, `city`, `metropolis`) support numbered painted variants (`<era>-<tier>-v2`, `<era>-<tier>-v3`, ...) chosen deterministically by `city.id` in `map/cityArt.ts` (`cityStem`). Variants inherit their base sprite's `cityScale.json` entry via `baseCityStem` so they share the same scale key and bottom alignment inside Walls and Alpine Redoubts.

- **Batch 1 (`ancient`, `classical`, `medieval`, `renaissance` × `town`, `city`, `metropolis`):** 24 painted variants (`-v2` and `-v3`, 3 total layouts per tier) generated from the corresponding base sprite reference on a `#FF00FF` chroma-key backdrop, keyed with border flood-fill + fringe despill, and aligned to each base sprite's ground-oval width and bottom edge on a 512×512 transparent canvas (PR #812).
- **Batch 2 (`industrial` × `town`, `city`, `metropolis`):** 6 painted variants (`-v2` and `-v3`, 3 total layouts per tier) generated with Gemini image generation from each tier's base sprite reference on `#FF00FF` using the same chroma-key, despill, and bottom-aligned 512×512 canvas pipeline (PR #813, issue #806).
- **Late-era bold skyline repaint (`modern`, `contemporary`, `future` × `town`, `city`, `metropolis`):** Repainted with fewer, 2–3× bolder iconic skyscrapers and chunky mid-rises on flat terrain-flush ovals (#1335) so late-game cities read clearly at strategic zoom instead of micro-clutter; the older dense `modern`/`future` `-v2`/`-v3` variants were retired.
- **Eras/tiers without variants** (such as `hamlet`, `machine`, `modern`, `contemporary`, and `future`) fall back automatically to the base `<era>-<tier>` sprite.


## Size-specific wall rings (`-town`, `-city`, `-metropolis`)

Every era (including Switzerland's Renaissance Bastion ring) ships dedicated `<era>-walls-town`, `<era>-walls-city`, and `<era>-walls-metropolis` rings in the shared 512 px frame with 128 px and 64 px Lanczos derivatives (Medieval prototype in #874, with the remaining eras in #865), and Constantinople's Theodosian double wall ships a dedicated `constantinople-walls-metropolis` ring (#1012) so its masonry, towers, and gate stay in scale at Metropolis size. Towns have lower curtain walls, slimmer towers/bastions, and a modest human-scale front gate; Cities and Metropolises expand circumference with finer, smaller-scale towers/bastions and longer curtain-wall bays around a wide transparent court so masonry scale stays proportional as cities grow. Hamlets, smaller Constantinople tiers (`constantinople-walls` for Hamlet/Town/City), and construction footings retain their existing base rings when a size-specific variant is absent.

All size-specific rings reuse the established ring centre, ground registration (`x=18..493`, `bottom=454`), front/back split (`WALL_CUT = 335`), and closed transparent courtyard. See `ancient-walls-size-tiers.prompt.txt`, `classical-walls-size-tiers.prompt.txt`, `medieval-walls-size-prototype.prompt.txt`, `walls-size-tiers.prompt.txt`, and `constantinople-walls-metropolis.prompt.txt` for the artwork prompts and asset preparation.

## Edge colour correction (2026-12-29, #4016)

`constantinople-walls` kept some of its magenta key colour in its partly transparent edge pixels, seen as a thin pink line at closest zoom on high-density screens. `tools/art/wall-edge-despill.py` removed it from those pixels only and resized the 128 px and 64 px files from the result; alpha and solid paint are unchanged. The late-era rings hold some of the same colour, but it does not show in play, so they were left alone.
