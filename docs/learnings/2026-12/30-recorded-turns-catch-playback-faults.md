## 2026-12-30: Check playback against recorded turns, both sides of the blow (Refs #4338)

- **Invented test scenes had one move or one blow each, so none showed that a blow landed during the march before it.** 32 turns from the AI traces did: 48 of 188 fights.
  They are now a fixture (`app/src/test/fixtures/recorded-fights.json`, used by `recordedFights.test.ts`), with the old playback lengths to compare against.
- **Check where the target stands too.** A count that looked only at the attacker missed the units that were struck and had already half left.
- **The engine writes a step's fights before its moves.** So a move after a blow in the event list may belong to the same step. Playback has to put them in order itself.
- **A shared budget can pass time from one fight to the next.** Letting each fight take only what it needs made a full queue 158 ms longer, because the slots are scaled together. Keep the old slots.
- **The 2D timeline exists twice.** `combatFx.ts` and `crates/client/src/combat_fx` must change together; `combatFx.wasm.test.ts` compares them, with a freshly built engine.
