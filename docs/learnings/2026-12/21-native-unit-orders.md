# Native unit orders: what to reuse, and the traps (2026-12-21)

Phase 2b, the unit orders the native iPhone screens were missing (`crates/native/src/unit_orders.rs`,
`crates/client/src/unit_orders.rs`, `UnitOrders.swift`): promotions, upgrades and Siege, Heal, Pillage, Disband,
auto-explore, auto-fire, ranged shots, routes with stops, raze, and the Declare War prompt.

- **Ask the core, not a port of the web's checks.** The web's `upgradeCheck` (`ui/UnitImprovements.tsx`) rebuilds
  the upgrade's tech, territory, Gold and supply checks in TypeScript. The native tray instead puts the order in a
  copy of the plan and calls `validate` (`ClientSession::refusal`): the refusal is the core's sentence with this
  turn's other orders counted, so it cannot drift. Its words differ from the web's ("Upgrading to Phalangite: needs
  Iron: ..."), so `short_blocker` also reads the core's `: needs X` form ("Needs Iron").
- **`std::ptr::eq` on clones is always false.** The first `split_actions` partitioned `all.iter().cloned()` by
  pointer equality with references into `all`: every button went to More. Partition by key.
- **A staged game needs `save_version`.** `ClientSession::load` of a `serde_json::to_string(&GameState)` fails with
  "incompatible rules version: saved None"; set `save_version` to `RULES_VERSION` on the JSON (the test helper in
  `crates/native/tests/client_unit_orders.rs` does). Tiles outside the units' sight are unexplored in a staged game,
  so a route test must stay near them (`ViewCost` refuses unexplored tiles).
- **Auto-explore is the client's job each turn.** The core keeps `automation: Explore` but only moves along the
  path the client sends; the web replaces each exploring unit's order with `explore_step` at Ready
  (`automation.ts::addAutomatedOrders`). The native session does the same at End turn (`explore_orders`, with
  `legatum-ai` as a direct dependency), so a scout told to explore moves on its own.
- **A child module keeps the session's fields private.** `unit_orders.rs` is declared inside `session.rs`
  (`#[path] pub mod unit_orders`), so it adds methods and one state field without widening `ClientSession`, and the
  parallel lanes only meet it in one `Request` variant, one snapshot field and the tap hook.
- **Don't promise what the tap doesn't queue.** The first Declare War page said "Declare War and attack" even when
  War started next turn and only the declaration was queued (a melee move into a team still at Peace is refused).
  The page now promises the attack only when War starts now, says "Order your Spearman to attack then" otherwise,
  and the native tests drive each branch (now, next turn melee, next turn ranged, ranged now).
- **One path for DeclareWar.** A second, local `war_declaration` that pushed the order itself bypassed
  `queue_diplomacy`'s one-order-per-empire slot, so the race and empire pages could not show it as "Declaring War"
  or cancel it. Every native declaration now goes through `legatum_client::diplomacy`.
- **Shared text has a width budget on the web phone.** Lengthening the promotion note for parity with the native
  tray broke `app/e2e/phone-promotion-tray.spec.ts` ("the note is one line" at 320×568), which CI's e2e-smoke does
  not run. Both now say the short line. Run a screen's `phone-*.spec.ts` at 320 whenever its text changes.
