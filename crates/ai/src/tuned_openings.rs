//! Exported by tools/league/export_tuned.py, which was retired (2026-12-25, issue 3163); nothing
//! regenerates this table. It goes when the opening policies are removed.
//! Hard v2 draws uniformly from Default, Rush, GreedyExpand, Snowball
//! and Economic (relative weight 1 each).
//! A genome of None plays the opening's built-in policy; Default is scripted Hard.
use crate::openings::Opening;

pub const SOURCE_RUN: &str = "tools/league/tuned-five-openings.json";
pub const SOURCE_MEMBERS_SHA256: &str =
    "94c40564464ef7159e80447534fa3f53b28064f61c3873da994017959bcef688";
pub const SOURCE_GENERATION: Option<u32> = None;
pub const OPENING_SCHEMA: u32 = 2;

/// Gene order the genomes below were written in; a test checks it against the code.
pub const GENE_NAMES: &[&str] = &[
    "settler_target",
    "settler_start",
    "settler_interval",
    "expand_target",
    "gold_save",
    "burst_count",
    "weak_percent",
    "war_army",
    "war_deadline",
    "capital_radius",
    "rush_timeout",
    "conquer_cities",
    "losses_limit",
    "recovery_turns",
    "defend_distance",
    "escort_radius",
    "builds.0.count",
    "builds.1.count",
    "builds.2.count",
    "builds.3.count",
    "research.0.priority",
    "research.1.priority",
    "research.2.priority",
    "research.3.priority",
    "escort",
    "primitives.escort_civilians_weight",
    "primitives.escort_civilians_threat",
    "primitives.escort_civilians_wait",
    "primitives.snipe_settlers_weight",
    "primitives.snipe_settlers_radius",
    "primitives.snipe_settlers_war_score",
    "primitives.scout_upkeep_weight",
    "primitives.scout_upkeep_minimum",
    "primitives.scout_upkeep_until",
    "primitives.scout_upkeep_intel_age",
    "primitives.save_and_burst_weight",
    "primitives.save_and_burst_reserve_percent",
    "primitives.weakest_target_weight",
    "primitives.weakest_target_distance",
    "primitives.coalition_march_weight",
    "primitives.coalition_march_leader_percent",
    "primitives.coalition_march_force_percent",
    "primitives.siege_persistence_weight",
    "primitives.siege_persistence_hp_percent",
    "primitives.barbarian_settler_guard_weight",
    "primitives.barbarian_settler_guard_threat",
    "primitives.market_first_economy_weight",
    "primitives.market_first_economy_horizon",
];

pub struct TunedOpening {
    pub opening: Opening,
    /// Relative draw weight; zero excludes this opening from the draw.
    pub weight: u32,
    /// Equilibrium share before the floor, in per mille; None for duel exports.
    pub equilibrium: Option<u32>,
    pub genome: Option<&'static [i32]>,
}

pub const TUNED: &[TunedOpening] = &[
    TunedOpening {
        opening: Opening::Default,
        weight: 1,
        equilibrium: None,
        genome: None,
    },
    TunedOpening {
        opening: Opening::Rush,
        weight: 1,
        equilibrium: None,
        genome: Some(&[
            0, 26, 34, 7, 0, 1, 11, 1, 126, 4, 60, 1, 0, 44, 1, 8, 3, 0, 1, 0, 228, 129, 0, 73, 0,
            43, 56, 14, 142, 1, 91, 300, 1, 170, 2, 201, 86, 216, 7, 18, 88, 62, 88, 80, 149, 34,
            91, 170,
        ]),
    },
    TunedOpening {
        opening: Opening::GreedyExpand,
        weight: 1,
        equilibrium: None,
        genome: None,
    },
    TunedOpening {
        opening: Opening::Snowball,
        weight: 1,
        equilibrium: None,
        genome: Some(&[
            5, 2, 0, 1, 1406, 4, 18, 6, 192, 6, 354, 2, 4, 44, 6, 6, 1, 4, 1, 2, 641, 0, 74, 395,
            2, 52, 13, 0, 300, 4, 49, 81, 2, 212, 30, 119, 50, 59, 9, 79, 28, 21, 162, 81, 4, 82,
            144, 236,
        ]),
    },
    TunedOpening {
        opening: Opening::Economic,
        weight: 1,
        equilibrium: None,
        genome: Some(&[
            5, 2, 22, 5, 0, 4, 67, 7, 96, 2, 294, 2, 4, 90, 3, 6, 1, 3, 1, 1, 374, 135, 280, 266,
            2, 0, 92, 12, 65, 2, 22, 97, 1, 0, 134, 140, 138, 121, 15, 165, 98, 71, 123, 51, 75, 0,
            82, 16,
        ]),
    },
];
