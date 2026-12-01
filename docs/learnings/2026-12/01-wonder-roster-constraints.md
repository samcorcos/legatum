## 2026-12-01: Replacing a world wonder runs into four hidden constraints

- **No wonder may share its tech with a resource reveal** (`eras_tests::no_world_wonder_shares_a_resource_reveal`). The obvious homes for the Suez Canal (Industrialization) and Fab 18 (Autonomous Systems) reveal Coal and Silicon, so they went to Railways and Robotics.
- **Identifiers are the PascalCase of the display name** (`eras_tests::identifiers_renamed_in_rules_52_load_from_their_old_names`). The Library of Alexandria keeps `GreatLibrary` because its painting, construction stages and film are keyed by it; the test names that one exception.
- **A wonder with a Production yield is a German Production building**: `data::is_production_building` reads the stat line, so each Production wonder costs a German city 1 Food (three since rules 83, one before).
- **The map drew nothing for a wonder without a painting** (`map/landmarks.ts` skipped it, and `constructionFx.ts` drew no near-zoom site). Unpainted wonders now show the far-tier badge at every zoom; `unlockArt.ts::UNPAINTED_WONDERS` lists them and a test checks the list stays true.
- Old identifiers kept as serde aliases mapped by era slot (`Pyramids` loads as `MaribDam`) so fixtures and archived states still decode; serialized names change, so every state hash holding a wonder changes and the pins move.
