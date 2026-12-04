# Online games need a host message for every engine query (2026-12-04)

"What would it take?" shipped for local games on 2026-11-29 and was silently missing online for days. The UI hid the button whenever the client had no `suggestDealGold`, and `RemoteClient` never had one, so nothing failed and no test noticed.

Online, the host's tab runs the engine and each guest has only its own fogged `PlayerView`. Any feature that asks the engine or an AI brain a question (a quote, a forecast, a plan) needs its own host message (`ClientMessage`/`ServerMessage` in `crates/wasm/src/host/protocol.rs`), a `welcome` flag so older hosts are never sent it, and an async path in the UI. Features computed from the view alone (advisor plans via `advisor_orders`, settlement hints) already work online.

When adding an optional `GameClient` method, decide in the same change what online games do, and test the online path (a client stub with the method missing).

Still local-only (deliberately): "One more turn" after victory and the training coach's why questions.
