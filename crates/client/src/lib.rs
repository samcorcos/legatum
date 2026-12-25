//! Legatum's player-side UI logic, shared by the native app and (later) the web: pure functions
//! over a `PlayerView` and the seat's pending orders. No engine session, no rendering, no
//! bindings: `crates/native` and `crates/wasm` call these and turn the answers into screens.
//!
//! Each module mirrors the TypeScript it will replace, named in its doc comment; the parity test
//! `app/src/client.wasm.test.ts` checks the two agree on real saves until each TS copy is gone.

pub mod account;
pub mod advisor;
pub mod age_cards;
pub mod air;
pub mod alarms;
pub mod campaigns;
pub mod city;
pub mod coalition;
pub mod combat_fx;
pub mod cycle;
pub mod deals;
pub mod diplomacy;
pub mod doomed;
pub mod empire_lists;
pub mod enemy_reach;
pub mod envelope;
pub mod fight;
pub mod founding;
pub mod goals;
pub mod icons;
pub mod intent;
pub mod ledger;
pub mod lens;
pub mod lobby;
pub mod look;
pub mod map_tap;
pub mod marks;
pub mod music;
pub mod observer;
pub mod path;
pub mod pickers;
pub mod plan;
pub mod postgame;
pub mod purchase;
pub mod reach;
pub mod rel;
pub mod report;
pub mod route;
pub mod savefile;
pub mod supply;
pub mod unit_facts;
pub mod unit_orders;

pub use founding::{FoundBlocker, found_city_blocker};
pub use intent::{PointerIntent, TapMode, pointer_intent};
pub use plan::{Decision, Plan, pending_decisions, units_needing_orders};
pub use reach::reach_tiles;
pub use route::{RouteOptions, RoutePreview, player_route, preview_route, preview_route_with};

#[cfg(test)]
mod deal_tests;
#[cfg(test)]
mod fight_tests;
#[cfg(test)]
mod map_tests;
#[cfg(test)]
mod route_tests;
#[cfg(test)]
mod tests;
