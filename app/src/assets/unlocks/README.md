# Painted unlock miniatures

Direction A, chosen by the user on 2026-10-11 (`docs/design/unlock-art/`): every building, faction replacement, wonder (Great Work), tile improvement and technology effect is a AI-generated tabletop miniature on a small patch of ground, in the same family as the city (`../cities/`) and unit (`../units/`) miniatures. Units keep their own art; nothing here duplicates them.

## Files

Each slug has `<slug>-256.png`, `<slug>-128.png` and `<slug>-64.png`, all transparent (RGBA, corners fully transparent). The exact prompt for each painting is in `docs/design/unlock-art/masters/`; the nine 1254 px PNG masters (eight buildings and the Royal Tomb goal) belong there too but live outside git (`tools/art/sources-manifest.json`): before regrading, fetch one with `python3 tools/art/fetch-sources.py docs/design/unlock-art/masters/<stem>.png`. Unlike most `docs/design` files, these nine are in the public archive, so anyone can fetch them with `LEGATUM_ART_SOURCES_URL` set as in CONTRIBUTING ("Art masters"). Contact sheets: `docs/design/unlock-art/buildings.png`, `buildings-2.png` and `tiles-effects.png`.

| Slug | What |
| --- | --- |
| `building-<kind>` | A building by its core `BuildingKind`, lower case: `building-library` is the Library, `building-forge` the Forge, `building-greatlibrary` the Library of Alexandria. |
| `building-<kind>-<faction>` | A faction's own building under its own name: `building-walls-switzerland` (Alpine Redoubt), `building-forge-germany` (Ruhr Foundry), `building-library-athens` (Lyceum). |
| `improvement-<kind>` and `improvement-<upgrade>` | Farm, Pasture, Quarry, Mine, and Irrigated Farm, Ranch, Deep Quarry, Deep Mine. An upgrade is the same subject grown richer. |
| `improvement-saltpetre-works`, `improvement-oil-well`, `improvement-quartz-mine` | Later-era resource works, downscaled from their painted map masters in `docs/design/improvements-painted/sources/`. |
| `effect-<tech>` | A technology's effect, painted as a scene that stands for the rule (the Siege lines of Mathematics, Machinery and Metallurgy are a catapult, a trebuchet and a bombard each on its own ground patch, painted 2026-11-22; they used to reuse the floating siege-prop paintings) (Irrigation: an irrigated field; Railways: a locomotive). Code of Laws has two: `effect-codeoflaws-buy` and `effect-codeoflaws-claim`. Unit upgrade lines show the two unit miniatures instead. |
| borrowed rows | A research effect row without its own painting may borrow one that shows the rule within one era (`unlockArt.ts::effectArtSlugOrUnit`): since rules 120 the second lines of Horsemanship (Pasture), Code of Laws and Banking (`project-gold`), Education (`project-science`), Ballistics (`effect-metallurgy`), and Electricity (University). `effect-replaceableparts`, `effect-flight`, and `effect-massmobilisation` are owed and draw the row's icon until painted; dedicated paintings are also wanted for the Ballistics, Education and Banking rows. |
| `project-<name>` | A city project by its core `IndustryProject`, lower case, painted 2026-11-22 when Gold and Science opened to every city: `project-gold` a mint and treasury yard, `project-science` an open-air scholars' terrace with an armillary sphere, `project-grow` (Egypt's Grow) a Nile field with a shaduf, `project-food` (the Food project, served once `IndustryProject::Food` lands) a provisions yard with a threshing floor, sacks and baskets of produce. Prompts beside the files. An unpainted project falls back to its yield's icon (`ItemArt.tsx`). |

## How the game uses them

`src/unlockArt.ts` is the only lookup (`itemArtUrl`, `effectArtUrl`, `unlockEntryArt`, `slugUrl`). Surfaces: the research cards and their unlock hovercards, the production list and queue (`ui/ItemArt.tsx`), the unlock moment card, the era-up takeover's "New this era", faction piece cards and the Guide. A missing file falls back to the engraved icon, and `src/unlockArt.test.ts` fails if any expected slug lacks a size.

Painted art needs about 24 px to read (legatum-ui); below that, surfaces keep the engraved icon.

World wonders (the roster approved in #499, rules 83): all nine wonders (`building-maribdam`, `-greatlibrary`, `-grandcanal`, `-venetianarsenal`, `-suezcanal`, `-highlandparkfordplant`, `-bletchleypark`, `-kennedyspacecenter`, `-fab18`) now ship painted card art (`unlocks/*-{64,128,256}.png`) and map-graded landmark art (`landmarks/*-256.png`, masters in `docs/design/unlock-art/masters/`), leaving `UNPAINTED_WONDERS` empty. All nine have three construction stages in `app/src/assets/construction/` (#792). The retired Pyramids, Hagia Sophia, Grand Bazaar, Royal Arsenal, Eiffel Tower and ITER paintings remain in git history.

India uses generated painted miniatures (given a ground patch by an image edit, 2026-11-22) `building-market-india-*` for its Revenue Office (Market replacement) and `building-imperialdiwan-*` for its great deed's building. Prompt records sit beside the assets.

The Royal Tomb is drawn only on the map: `../landmarks/goal-royaltomb-256.png`, an Old Kingdom walled precinct with a battered mastaba, from the master in `docs/design/unlock-art/masters/`.

## Card art and map art (2026-11-22)

The painted world wonder that stands on the map (`building-greatlibrary`) has two copies. `../landmarks/<slug>-256.png` is the map painting, graded to the towns' palette with its ground washed into the hex (`map/landmarks.ts` `landmarkArtUrl` draws it). The files here are the same painting with that grade undone and the ground firmed up (`tools/art/card-grade.py`), because on cards beside ungraded neighbours the map grade read as washed out (art audit 2026-11-22). The Oil Well and Quartz Mine cards were lifted the same way. New pieces go through `tools/art/unlock-art.py RAW.png <slug>` (edge key, fit to the set's footprint, no grade).
