# Engine dumps hid the values the tests were written to check (2026-12-25, #3165)

- **What `(expect(a).toMatchSnapshot(), void (b))` means in `app/src/test/*.wasm.test.ts`:** the test once said `expect(a).toEqual(b)`, with `a` from a TypeScript engine. `b` is now worked out and thrown away. Where `b` was a second engine, both sides are now the same Rust engine and the dump checks nothing about the rule. Where `b` was a hand-written value, a real check was lost.
- **A dump accepts a stale expectation.** In `purchases.wasm.test.ts` the discarded value for healing in the field was 10. The game gives 15, because the fixture knows Replaceable Parts (+5). The game was right and the test was out of date, and nothing said so.
- **When replacing one:** restore `b` first if it was written by hand, and look up the rule when it fails. If a check on `core` already stands beside the dump, delete the dump. For tables, check a relation instead, such as a breakdown's parts adding up to its total.
- Delete the matching `__snapshots__/*.snap` in the same change: with `CI` set, vitest fails on snapshots nothing uses.
