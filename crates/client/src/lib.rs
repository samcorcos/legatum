//! Lobby setup, market quotes, reports and the razing forecast used by the web client and host.

mod city;
pub mod combat_fx;
mod diplomacy;
mod founding;
mod icons;
pub mod lobby;
pub mod market;
mod pickers;
pub mod plan;
pub mod postgame;
mod rel;
pub mod report;
mod stock;
mod supply;

#[cfg(test)]
mod air_tests;
#[cfg(test)]
mod tests;
