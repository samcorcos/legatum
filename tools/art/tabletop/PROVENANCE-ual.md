# Where `ual.npz` and `ual.json` come from

- **Source:** the Universal Animation Library (Standard) by Quaternius, https://quaternius.com/packs/universalanimationlibrary.html,
  file `UAL1_Standard.glb` (SHA-256 `69591853d817488edaa8fd9bf8fc1d821eaeaf789f8627b3cd23b41c4ed67997`).
- **Licence:** CC0 1.0, https://creativecommons.org/publicdomain/zero/1.0/. Checked on the author's page on 2026-12-23.
- **What is here:** numbers only. `ual.npz` holds each bone's turn and place in `Idle_Loop` and `Walk_Loop`; `ual.json` holds the
  library skeleton's rest joints and how far the walk has gone at each of its frames. None of the library's figure is here or in the game.
- **Checked against the source:** `Idle_Loop` agrees with the author's file to within 0.04 degrees (five bones, 16 frames each).
- **What we make from it:** `idle.py` puts the clip's small turns of the trunk and shift of the hips on the stances of our own
  people on foot, and works out their arms and legs itself. Their figures, weapons, strikes and falls are
  Legatum's own. The six riders' upper bodies take the same turns; their horses' and the War Elephant's movements are not from the library. `spears.py` puts the feet and hips of `Walk_Loop` on the Spearman's march. `walk.py` makes the legs of the Settler's march from one foot of it: how it rolls, rises and swings. How far and how wide she steps is Legatum's own. The clips `idle.py` writes are listed in `app/src/assets/PROVENANCE.md`.
- SHA-256 of `ual.npz`: `c7ef330b21b794330684a2978de89514be70379b8b5b0e52dce3110c4833c74d`.
