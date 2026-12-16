# A ruin's Science can look like nothing happened

2026-12-16, from a Russia playtest's live narration. The player saw the ruin card, then asked "did I get the thing?"

Research completes at most one technology per turn. So a bank larger than the current tech's cost carries over rather than finishing several techs. On turn 9 that player already had 49 Science banked toward Bronze Working (cost 26), mostly from the Grand Canyon's +50 on turn 7, and then found +25 at a ruin.

Bronze Working was finishing that turn anyway. The engine's `RuinResearch` correctly reported `completes: false` (the find didn't cross the threshold) and `turns_saved: 0`. The card printed exactly that: "0 future turns saved" and "49 → 74 / 26". It never said the tech completed or where the 25 went. The extra Science then sat banked for three turns until Iron Working (56) finished.

Fix: when `progress_before >= cost`, the card says the tech completed with Science already banked and that the find carries over, giving the new bank (`app/src/celebrate/moments.ts::ruinText`). To diagnose this kind of report, replay the upload with `game_dump` built at the game's `engine_commit` and read `science_stored` per turn in `snaps.jsonl`.
