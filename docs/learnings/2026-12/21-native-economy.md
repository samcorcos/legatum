# Native economy and empire orders: what the session had to learn (2026-12-21)

Buying a build with Gold, city automation, the faction goal's actions and free technologies, the research goal and
Science conversion, and Byzantium's Buy a city on the native screens (`crates/native/src/economy.rs`,
`crates/client/src/goals.rs` and `purchase.rs`, `NativeEconomy.swift`).

- **City automation is the client's job, not the core's.** `Order::SetCityAutomation` only records the choice; the
  web's Ready asks `city_automation_orders` (the AI's chooser, on the player's own view) for each automated city's
  next build and sends those orders with the turn. A native session that only forwarded `SetCityAutomation` left
  automated cities idle for ever. The native End turn now calls the same `legatum_wasm::city_automation_orders_json`
  before resolving (`orders_with_automation`), and only when a city is automated: it serialises the whole view.
- **A child module reads the session's private state without widening it.** `economy.rs` is declared inside
  `session.rs` with `#[path = "economy.rs"] pub mod economy;`, so it is `session::economy` and sees the session's
  private fields and methods (`plan`, `edit_plan`, `select`). The alternative, `pub(crate)` on a dozen fields,
  would have collided with every parallel lane editing the same struct. Its requests are their own serde enum,
  tried before the session's (`economy_call`), so this lane added no `Request` variants.
- **A test can set up any goal state by editing the save.** Take `game_save()`, drop `archive` and
  `ai_opponent_memory` (the archive must match the state's hash), read it with
  `legatum_wasm::json::state_from_value`, change the `GameState` (Gold, a city's population, an Agoge and a
  veteran's XP, `goal_rule = Sakoku`, `free_techs_pending`, a rival town touching your land) and load the text with
  `ClientSession::load`. This reaches every goal action in a turn-1 game, where playing to it would take hundreds
  of turns.
- **Japan is gone as a faction (aliased to India), but Sakoku still exists as a goal rule** (`Player::goal_rule`).
  The native goal row handles it like the web does, reading `view.actions.sakoku`.
- **The free technologies are a decision until chosen** (TS `pendingDecisions` kind `freeTechs`); the Rust
  `pending_decisions` now lists them first, as `Decision::FreeTechs` (`kind: "free_techs"`), and Next opens the
  choice. The goal action is not a decision on native (the web asks once per game with `goalDecisionSeen`); it is a
  row over the turn button instead.

## From the #2359 reviews (2026-12-21)

- `NativeGame.send` already plays the haptic (`Feel.after` commits when `snapshot.orders` changes, buzzes on a notice). A view that also calls `Feel.commit()` before an order request plays two; a success that sets `snapshot.notice` plays the refusal buzz. A success closes its page and leaves the order's own trace instead (the goal row's "Kindling the New Fire", "Retiring Hoplite at turn end" with its ×). Rule now in `legatum-ui`.
- The core's research goal (`eras::research_path`) queues every prerequisite plus the two-era foundation, oldest era first: not "the goal's era first". Copy that describes a core rule has to be read against the core, not the web panel it ports.
