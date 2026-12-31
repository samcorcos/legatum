# Building 3D models (user, 2026-12-23)

Four rules for models made for the 3D map (`docs/design/decisions/2026-12/21-optional-3d-map.md`): farms and landscape (#2817), units (#2818), and cities when that work resumes. The painted 2D map is the reference and the floor for likeness, colours and kit; 3D unit size and resting pose come from `SKILL.md`, and facing from `docs/design/decisions/2026-12/31-3d-units-face-their-enemies.md`. Adapted from a public Blender guide (x.com/semichenkko/status/2125607927939551327) and checked against what the study found.

## 1. Measure the reference before modelling

Before any geometry, write a parts list (`parts.json` beside the build script) from the painted piece at the same seat, turn, camera and zoom:

- the whole piece's width and height on screen in CSS px at 1.25x and 2.4x;
- each main part: its position, width and height as a share of the whole, its colour, and the part it attaches to;
- the counts that make it read: roofs, towers, crop plots, figures.

The lead checks the list before modelling starts; don't wait for the user. A perspective picture can't be measured reliably, so work out hidden sides from a flat front, side or top view (one view per file, plain ground, no shadows) or from known real dimensions.

*Why:* at build V561 the study's two main cities still measured about 108 x 65 CSS px against about 145 x 100 in the painting at 1.25x. A size check belongs before the first build.

## 2. Pass by numbers, and stop after three rounds

Set the targets before the first render, then compare each render with the painting in the same frame. Defaults:

| Check | Pass |
| --- | --- |
| Width and height on screen, 1.25x and 2.4x | within 10% of the painting, or of the target size the brief sets under the 3D rules in `SKILL.md` |
| Counts from the parts list | match the list |
| Light and dark contrast inside the piece's outline | at least 0.8 of the painting's |
| Gaps between a part and the part it attaches to | none |
| The change this round was meant to make | visible at 1.25x without zooming in |

Each fix names a number ("raise the hall roof from 6 to 9 px"), not a feeling. After three rounds without a pass, stop that piece, show the user the pair with the numbers still missed, and carry on with other work. Don't start a fourth round of small edits: the shape or the source is wrong. Passing the numbers is the entry ticket; the art review still judges the look in the running game.

**Siege gear: keep the current models (user, 2026-12-28, #3519).** Sam chose this over the redesign in #3524, for these five models only. No further work on them is planned. The test findings, kept apart from Sam's choice, are in `docs/design/decisions/2026-12/24-siege-gear-on-the-3d-map.md`.

## 3. The critic didn't build it

The critic is a fresh agent that made no part of the piece or its earlier versions. It gets only the render, the painting in the same frame and the parts list, not the builder's notes. It returns a verdict and at most five problems, worst first, each with a fix in numbers. A review by anyone who made part of the piece is a self-check and doesn't count as the independent art review.

## 4. Script what you can measure; start from a good model for what must be sculpted

- **Script in Blender:** buildings, walls, bridges, fences, carts, cannon, ships' hulls, field plots.
- **Start from a well-made source model:** people, horses, elephants and other animals. Then fit, rig, bake, reduce and animate it in Blender. Scripted figures come out as toys; three rounds of scripted Spearmen moved further from the painting (`docs/learnings/2026-11/25-3d-unit-premium-look-source-models.md`). `tools/art/war-elephant/` is a whole example: a CC BY sculpt, riders from shipped packs, a scripted howdah and a check against the parts list.
- **Sources:** CC0 or CC BY models, recorded in PROVENANCE and the licence files. A paid model generator needs its cost and output terms approved by the maintainer first, like any paid art tool.

## Tools

Run Blender in the background from saved scripts (`blender -b --factory-startup --python <script>`), so every step can be rerun. Don't use the live Blender connector (MCP) for game art: it runs generated code in an open scene with no safeguards, and its result can't be rebuilt from a script.
