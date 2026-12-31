//! Lobby setup, market quotes, the post-game report and the razing forecast used by the web client and host.

pub mod combat_fx;
mod diplomacy;
pub mod lobby;
pub mod market;
mod names;
pub mod plan;
pub mod postgame;
mod rel;
mod stock;

#[cfg(test)]
mod air_tests;
#[cfg(test)]
mod tests;
