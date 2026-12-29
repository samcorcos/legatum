//! Where known enemies can catch a unit that is walking away. Mirrors `app/src/enemyReach.ts`
//! (the p881 horseman, 2026-10-11).
//!
//! Every unit takes one step per movement round whatever its moves (core `rules/movement.rs`),
//! and a melee unit ordered to attack follows its target. So an enemy with `m` moves that starts
//! `k` steps from a tile next to my unit's position can strike in round `k + 1` (needs
//! `k + 1 <= m`), and a unit that steps away is hit where it stood. My unit stands on its j-th
//! route tile at the start of round j + 1, so that tile is dangerous when some enemy can be next
//! to it by then. Only enemies in the view count (fog is never read), and ranged shots and city
//! strikes land before anyone moves, so no route can dodge them.

use crate::rel::at_war;
use legatum_core::data::COAST_MOVES;
use legatum_core::view::{PlayerView, UnitView};
use legatum_core::{Faction, Hex, PlayerId, Terrain};
use std::collections::{BTreeMap, BTreeSet};

/// TS `isThreat`: at War, except barbarians when they spare the viewer (the Celts).
pub fn is_threat(view: &PlayerView, owner: PlayerId) -> bool {
    at_war(view, owner) && !(owner.is_barbarian() && view.faction_of(view.me) == Faction::Celts)
}

/// One enemy: its moves this turn and the steps to each tile it can reach.
struct Field {
    owner: PlayerId,
    moves: i32,
    steps: BTreeMap<usize, i32>,
}

/// The viewer's known military threats, with the tiles they can reach by step count (TS
/// `EnemyReach`).
pub struct EnemyReach<'v> {
    view: &'v PlayerView,
    fields: Vec<Field>,
}

fn on_coast(view: &PlayerView, at: Hex) -> bool {
    view.tile(at)
        .is_some_and(|t| matches!(t.terrain, Some(Terrain::Coast | Terrain::Ocean)))
}

/// TS `stepField`: steps from `unit` to every explored, passable tile within `limit` steps
/// (breadth-first; terrain cost is ignored, as a round is one step).
fn step_field(
    view: &PlayerView,
    unit: &UnitView,
    limit: i32,
    can_embark: bool,
    can_cross_ocean: bool,
) -> BTreeMap<usize, i32> {
    let mut steps = BTreeMap::new();
    let Some(start) = view.index(unit.pos) else {
        return steps;
    };
    steps.insert(start, 0);
    let mut frontier = vec![unit.pos];
    for step in 1..=limit {
        let mut next = Vec::new();
        for from in &frontier {
            for h in from.neighbors() {
                let Some(i) = view.index(h) else {
                    continue;
                };
                let tile = &view.tiles[i];
                let passable = if tile.terrain == Some(Terrain::Ocean) {
                    can_cross_ocean
                } else if tile.terrain == Some(Terrain::Coast) {
                    can_embark
                } else {
                    view.tile_move_cost_at_for(unit.owner, i).is_some()
                };
                if steps.contains_key(&i) || !tile.explored || !passable {
                    continue;
                }
                steps.insert(i, step);
                next.push(h);
            }
        }
        frontier = next;
    }
    steps
}

impl<'v> EnemyReach<'v> {
    /// TS `enemyReach`.
    pub fn new(view: &'v PlayerView) -> Self {
        // Never probe hidden enemy research: only project Coast approaches for empires with a
        // unit visibly embarked on Coast right now.
        let ocean: BTreeSet<PlayerId> = view
            .units
            .iter()
            .filter(|u| {
                view.tile(u.pos)
                    .is_some_and(|t| t.terrain == Some(Terrain::Ocean))
            })
            .map(|u| u.owner)
            .collect();
        let embarked: BTreeSet<PlayerId> = view
            .units
            .iter()
            .filter(|u| on_coast(view, u.pos))
            .map(|u| u.owner)
            .collect();
        let fields = view
            .units
            .iter()
            .filter(|u| u.military && u.hp > 0 && u.max_moves > 0 && is_threat(view, u.owner))
            .map(|u| {
                let moves = u.max_moves
                    + if on_coast(view, u.pos) {
                        COAST_MOVES
                    } else {
                        0
                    };
                Field {
                    owner: u.owner,
                    moves,
                    steps: step_field(
                        view,
                        u,
                        (moves - 1).max(0),
                        embarked.contains(&u.owner),
                        ocean.contains(&u.owner),
                    ),
                }
            })
            .collect();
        Self { view, fields }
    }

    /// Whether any known enemy could ever matter (skips work for a quiet map).
    pub fn any(&self) -> bool {
        !self.fields.is_empty()
    }

    /// True when a known enemy can strike a unit standing on `hex` at the start of round `round`
    /// (1 is before anyone has moved). `last`: the unit has stopped there for the turn.
    pub fn threatened(&self, hex: Hex, round: i32, last: bool) -> bool {
        self.threatened_for(hex, round, last, true)
    }

    /// Attacking an escort on a peak never lets an ordinary army capture its Settler.
    pub fn threatened_for(&self, hex: Hex, round: i32, last: bool, military: bool) -> bool {
        let sheltered = !military
            && self
                .view
                .tile(hex)
                .is_some_and(|t| t.terrain == Some(Terrain::Mountains));
        self.fields.iter().any(|f| {
            if sheltered && !self.view.can_cross_mountains(f.owner) {
                return false;
            }
            // The enemy acts in rounds 1..moves; striking a unit that arrives at `round` means
            // acting in round + 1 or later.
            if round + 1 > f.moves {
                return false;
            }
            // A unit that has stopped for the turn is attackable in every later round, so it
            // needs only `moves - 1` steps.
            let within = if last { f.moves - 1 } else { round };
            hex.neighbors().iter().any(|n| {
                self.view
                    .index(*n)
                    .and_then(|i| f.steps.get(&i))
                    .is_some_and(|s| *s <= within)
            })
        })
    }
}
