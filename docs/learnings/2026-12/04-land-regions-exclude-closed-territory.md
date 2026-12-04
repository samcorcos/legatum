# Land regions leave closed territory out

- **Date:** 2026-12-04 (`crates/ai`, PR for the Celtic camp watch).
- **Symptom:** a Hard AI at Peace with the Celts sent no units and declared no war against a goal camp one tile inside Celtic land, though the march fit the countdown. A camp on the border worked.
- **Cause:** `Ctx::land_region` is the connectivity of land we may enter *today*, so a rival's closed territory belongs to no region. `military.rs::free_tile_for` requires the tile to share the unit's region, so a path planned "as if the declaration had happened" still could not cross a closed tile. The destination tile skipped the check, which is why the border camp passed.
- **Fix:** a post-declaration path (`contest.rs::march_turns_to` with `opened`) checks only occupancy and `mil_dest` reservations on intermediate tiles; the region check stays for ordinary paths.
- **Rule of thumb:** any planner that prices a move after a declaration must not reuse `free_tile_for` for the tiles the declaration opens.
