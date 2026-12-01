//! Diagnostics only: how far each waiting operation gets towards the safe target capture
//! behind gene `operation_assembly_capture` (`operation.rs`). Off unless a measurement
//! (`crates/sim/examples/rush_ladder.rs --assembly-trace 1`) turns it on for its thread; it
//! never changes an order and it counts the same way whatever the gene's value.
use legatum_core::{CityId, PlayerId};
use std::cell::RefCell;

/// The deepest precondition one waiting operation satisfied on one seat-turn. Each stage
/// implies the ones before it.
pub const STAGES: [&str; 8] = [
    "waiting, not assembling",
    "assembling, not at war with the target's team",
    "at war, target or its tile not visible or not the enemy's",
    "visible enemy target with HP left",
    "target at 0 HP, a military unit on its tile",
    "empty 0 HP target, no free adjacent melee land unit",
    "adjacent melee unit, none allowed to step in safely this turn",
    "capture available",
];

/// One seat-turn that found the target at 0 HP (stage 4 or later).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ZeroHp {
    pub turn: u32,
    pub player: PlayerId,
    pub target: CityId,
    pub stage: usize,
}

/// Counts since the last `take`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Funnel {
    /// Waiting seat-turns by deepest stage reached (`STAGES`).
    pub stages: [u64; 8],
    /// Seat-turns on which the operation attacked instead of waiting.
    pub attacking: u64,
    /// Every waiting seat-turn that found the target at 0 HP.
    pub zero_hp: Vec<ZeroHp>,
}

thread_local! {
    static LOG: RefCell<Option<Funnel>> = const { RefCell::new(None) };
}

/// Start counting on this thread.
pub fn enable() {
    LOG.with(|l| *l.borrow_mut() = Some(Funnel::default()));
}

/// The counts since the last call (empty while off).
pub fn take() -> Funnel {
    LOG.with(|l| {
        l.borrow_mut()
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    })
}

pub(crate) fn enabled() -> bool {
    LOG.with(|l| l.borrow().is_some())
}

pub(crate) fn waiting(stage: usize, turn: u32, player: PlayerId, target: CityId) {
    LOG.with(|l| {
        if let Some(f) = l.borrow_mut().as_mut() {
            f.stages[stage] += 1;
            if stage >= 4 {
                f.zero_hp.push(ZeroHp {
                    turn,
                    player,
                    target,
                    stage,
                });
            }
        }
    });
}

pub(crate) fn attacking() {
    LOG.with(|l| {
        if let Some(f) = l.borrow_mut().as_mut() {
            f.attacking += 1;
        }
    });
}
