# Enforce online query parity in the type checker, not by memory (2027-01-02)

`settlementAnswer` and `settlementFill` shipped on `WasmClient` as optional `?` methods on `GameClient` with a comment saying "Local games only", repeating the exact same online-parity omission as `suggestDealGold` a month earlier (`2026-12/04-online-host-messages-for-engine-queries.md`). In an online game both the host and guests play through `RemoteClient`, so every online player lost the Peace table's accept/decline verdict on city demands (#5382).

**What actually prevents repeats (#5383):**
1. Keep host-authoritative gameplay queries **required** on `GameClient` (`forecast`, `assault`, `combinedForecast`, `razeLostAircraft`, `dealQuote`, `settlementAnswer`, `settlementFill`), and assert `OptionalKeys<GameClient>` equals an explicit allowlist (`AllowedOptionalGameClientKeys` in `app/src/client.ts`) so any new `foo?` method fails `tsc`.
2. Return explicit query states (`QueryResult<T>`: `done` | `asking` | `no_reply` | `unsupported`) rather than overloading `null`, and never collapse `asking` or `no_reply` into a boolean refusal inside search/refit logic (`lockedState` and `searchSettlementFix`).
3. Maintain one table-driven solo-vs-online parity test (`app/src/net/queryParity.wasm.test.ts`) keyed by `Record<RequiredParityQuery, ...>` over a real `RemoteClient` ↔ `BrowserHost` socket so adding a query without a parity case fails `tsc`.
