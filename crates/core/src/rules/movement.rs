//! Movement in rounds with simultaneous intent resolution: the heart of simultaneous turns.
//!
//! Every player's units move at the same time. Movement runs in rounds until nobody declares a
//! step. Hostile contacts are simultaneous; same-owner traffic takes priority by lowest unit id.
//!
//! # One round
//!
//! 1. **Snapshot and declare.** Every unit with a goto, moves left and not stopped for the turn
//!    declares one step: the first tile of its path to the goto. The path comes from the land
//!    pathfinder, routing around tiles held by hostile units or cities (unless that tile is the
//!    goto: stepping there is an attack). A lower-id friend's reserved step can cost one
//!    movement round of waiting; it is routed around only when that arrives sooner in turns.
//!    **Friends that stay put are passed through, never ended on** (Civ 6, user
//!    2026-10-21): a same-class friend of the unit's team that is parked, out of moves or
//!    attacking in place is a tile the route may cross. A route that starts across such
//!    friends is one atomic **hop**: the unit lands on the first tile beyond them and pays
//!    for every tile it crossed, so no round ever ends with it on a friend. A hop it cannot
//!    pay for this round waits for next turn on the last free tile it passed; with no
//!    landing (an enemy beyond, the goto is the friend's tile, a run of friends too dear to
//!    cross) the step into the friend fails as a block. A route avoiding friends that move
//!    out wins whenever it arrives in as few turns (`path::route_around_friends`, the
//!    costing shared with the AI and the client; `path::hop`). A confirmed step is used only
//!    while it passes these same checks; otherwise the
//!    confirmation is cleared and repathed, unless the order requires stopping on a block.
//!    A constrained route keeps its destination and waits for a new order. If no such
//!    route exists the plain terrain path is used. A unit may step if it
//!    has moves ≥ the step cost, or always at full moves (so every unit can take one step per
//!    turn). A unit that cannot step stops for the turn. No path at all: goto cleared.
//! 2. **Classify each step** against the snapshot:
//!    - a civilian stepping into a tile with any hostile unit or city is blocked;
//!    - a military unit stepping into a hostile military unit's tile attacks it (a garrison
//!      absorbs the attack on its city), or, with no hostile military there, a hostile city's
//!      tile attacks the city. If the defender is simultaneously stepping into the attacker's
//!      tile (a swap), the pair fights one **meeting engagement** instead;
//!    - a military unit stepping onto a lone hostile civilian moves in and captures it if it
//!      advances;
//!    - anything else is a plain move.
//! 3. **Engagements.** Melee attacks (defender gets terrain and fortify), swap meetings, and a
//!    meeting for every hostile military pair claiming the same empty tile or an ungarrisoned
//!    0-HP city (three-way contests: every hostile pair fights once). The ruined city does not
//!    absorb these attacks. Two enemies of the city's owner never meet there: force decides
//!    which of them enters (`settle_by_force`). Meetings use `combat::unit_meeting_strength` for both sides.
//!    **Strike, then retreat** (G21): a unit attacked in melee while stepping away takes the
//!    hit where it stands, without fortification (terrain still counts), and if it survives it
//!    completes its step; its melee attacker then advances into the vacated tile (a winner
//!    takes the tile, 2026-12-04). Outrider is the exception when melee began beyond adjacency: a
//!    pre-Modern horse that steps away evades the attack, and its attacker does not follow it.
//!    A civilian that a hostile
//!    military unit steps onto is still pinned and captured: a capture is its hit.
//! 4. **Damage.** Every fight is computed from the snapshot and all damage is applied together,
//!    so mutual kills happen. Every unit that attacked (including meeting participants) has its
//!    movement ended for the turn and its fortification cleared. **One attack per order**
//!    (G18, rules 121): every surviving unit that attacked (including meeting participants and
//!    assaults on an ungarrisoned 0-HP city) ends its order when movement is over, whether or
//!    not the target survived or the attacker advanced; it returns to the order queue and never
//!    re-attacks next turn.
//!    **Peaceful contests** (Sam, 2026-11-22). Units of different teams that are not at war
//!    with each other stepping onto the same tile (no city there) never fight: the team with
//!    the most combined strength among its claimants (meeting strength after damage; civilians
//!    0) keeps its claim, as force decides a fallen city (`settle_by_force`), and every other
//!    team's claimant stays put with a MoveBlocked naming the winner and both totals. Equal
//!    best totals are drawn by seed, turn and tile (`settle_peaceful_contest`).
//! 5. **Advance, military first.** A military claimant of tile T advances iff it survived, is
//!    not pinned, wins the surviving claims to T, no hostile military unit is left
//!    alive on T, any hostile city on T is at 0 HP (capture), and a
//!    friendly military unit on T advances out of it. The enemy it attacked counts as such a
//!    unit when it was stepping away, as does the garrison of a 0 HP city that attacks out
//!    (`may_leave`): it holds T only if its own step fails. The last rule makes friendly chains and
//!    cycles resolve together: every candidate starts as succeeding and failures propagate
//!    along "depends on the unit leaving my target" links to a fixpoint, so a blocked link
//!    blocks everything behind it while a closed cycle all moves. Two or more friendly claimants
//!    of one tile take turns by unit id if they share an owner, except at a barbarian camp: when
//!    several military units of one empire can enter the same barbarian camp in the same movement
//!    round, a Scout enters only if no other eligible military unit of that empire can, with
//!    lowest unit id first within each group. Other friendly claimants bounce except at a defeated
//!    enemy city: if this stage broke the city and killed its garrison, the strongest surviving
//!    eligible melee participant captures (ties to lowest unit id); otherwise the healthiest
//!    eligible teammate captures, with ties broken by meeting strength then lowest unit id
//!    (falling back to the next eligible captor if its path fails).
//!    The owner's units stepping into their own assaulted city are not claimants but its
//!    supporters (designer, 2026-11-15): they share with the garrison what gets past the
//!    city's HP, each adds its counterattack, and if the garrison fell the one that can soak
//!    the most enters as garrison (`reserves`, `battle::carried_damage`, `battle::soak`).
//! 6. **Advance, civilians** by the same rules, with military final positions known: a
//!    civilian cannot end on a tile a hostile military unit holds or enters.
//! 7. **Apply.** Advancing units move and pay the step cost (0 moves left if they fought);
//!    a non-ranged military unit entering a 0 HP city captures it; a military unit ending on a hostile
//!    civilian captures it (0 moves); the first unit to enter a ruin explores it. Units that did
//!    not advance stop for the turn, except waiting own traffic when their owner made progress.
//!    Newly seen tiles are revealed.
//!
//! Waiting same-owner traffic retries only after a round with an advance by their owner. Each such round
//! spends at least one move; a round without progress stops every claimant, so movement terminates.

use super::battle::{self, Fight, FightKind, Target};
use super::units::explore_ruin;
use super::{hostile, is_military};
use crate::combat;
use crate::data;
use crate::events::{Event, PursuitOutcome};
use crate::flat_map::FlatMap;
use crate::hex::Hex;
use crate::path;
use crate::rng::purpose;
use crate::state::{GameState, Unit};
use crate::types::*;
use crate::view::{PlayerView, UnitView};
use crate::visibility;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

pub(crate) enum TurnStart<'a> {
    BTree(&'a BTreeMap<UnitId, Hex>),
    Flat(&'a FlatMap<UnitId, Hex>),
}

impl TurnStart<'_> {
    #[inline]
    fn contains_key(&self, id: &UnitId) -> bool {
        match self {
            Self::BTree(m) => m.contains_key(id),
            Self::Flat(m) => m.contains_key(id),
        }
    }

    #[inline]
    fn get(&self, id: &UnitId) -> Option<&Hex> {
        match self {
            Self::BTree(m) => m.get(id),
            Self::Flat(m) => m.get(id),
        }
    }
}

/// A hidden border must not change the direction of a walk that starts in sight.
/// Unknown ground is a possible exit, as in the route preview. Actual steps still
/// check the real terrain and borders before spending movement.
fn exits_from(state: &GameState, owner: PlayerId) -> Vec<i32> {
    let view = crate::view::order_check_view(state, owner);
    let map = view.tiles.terrain_map(view.width, view.height);
    view.exit_distances_for(map, owner, |h| {
        view.tile(h)
            .is_some_and(|t| view.passage_allowed(owner, UnitKind::Scout, t.owner))
    })
}

/// A unit may step if it can pay for it, or always when it still has full moves.
pub fn can_step(moves_left: i32, max_moves: i32, cost: i32) -> bool {
    moves_left > 0 && (moves_left >= cost || moves_left == max_moves)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    Move,
    Attack(Target),
    /// Swap with a hostile military unit: one meeting engagement.
    Meet(UnitId),
}

#[derive(Clone, Copy, Debug)]
struct Intent {
    unit: UnitId,
    owner: PlayerId,
    military: bool,
    from: Hex,
    to: Hex,
    cost: i32,
    step: Step,
    /// The attack is legal, but its destination cannot be occupied by this unit.
    attack_only: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Occ {
    military: Option<UnitId>,
    civilian: Option<UnitId>,
    city: Option<CityId>,
}

impl Occ {
    #[inline]
    fn is_empty(self) -> bool {
        self.military.is_none() && self.civilian.is_none() && self.city.is_none()
    }
}

/// Flat per-tile occupancy grid paired with a sparse list of occupied tile indices.
/// Reused across movement rounds so clearing is O(occupied) and lookups are O(1).
struct Occupancy {
    width: i32,
    height: i32,
    grid: Vec<Occ>,
    occupied: Vec<usize>,
}

impl Occupancy {
    fn new(map: &crate::state::Map) -> Self {
        let mut occ = Self::empty();
        occ.prepare(map);
        occ
    }

    fn empty() -> Self {
        Self {
            width: 0,
            height: 0,
            grid: Vec::new(),
            occupied: Vec::new(),
        }
    }

    fn prepare(&mut self, map: &crate::state::Map) {
        self.width = map.width;
        self.height = map.height;
        let len = map.len();
        if self.grid.len() != len {
            self.grid.clear();
            self.grid.resize(len, Occ::default());
            self.occupied.clear();
        } else {
            for &i in &self.occupied {
                self.grid[i] = Occ::default();
            }
            self.occupied.clear();
        }
    }

    #[inline]
    fn index(&self, h: Hex) -> Option<usize> {
        let (c, r) = h.to_offset();
        if c < 0 || r < 0 || c >= self.width || r >= self.height {
            None
        } else {
            let idx = (r * self.width + c) as usize;
            (idx < self.grid.len()).then_some(idx)
        }
    }

    fn rebuild(&mut self, state: &GameState) {
        self.width = state.map.width;
        self.height = state.map.height;
        let len = state.map.len();
        if self.grid.len() != len {
            self.grid.clear();
            self.grid.resize(len, Occ::default());
            self.occupied.clear();
        } else {
            for &i in &self.occupied {
                self.grid[i] = Occ::default();
            }
            self.occupied.clear();
        }
        for u in state.units.values() {
            let Some(i) = self.index(u.pos) else {
                continue;
            };
            let o = &mut self.grid[i];
            if o.is_empty() {
                self.occupied.push(i);
            }
            let slot = if is_military(u.kind) {
                &mut o.military
            } else {
                &mut o.civilian
            };
            slot.get_or_insert(u.id);
        }
        for c in state.cities.values() {
            let Some(i) = self.index(c.pos) else {
                continue;
            };
            let o = &mut self.grid[i];
            if o.is_empty() {
                self.occupied.push(i);
            }
            o.city.get_or_insert(c.id);
        }
    }

    #[inline]
    fn at(&self, h: Hex) -> Occ {
        self.index(h).map_or_default(|i| self.grid[i])
    }

    #[inline]
    fn set_military(&mut self, h: Hex, unit: Option<UnitId>) {
        if let Some(i) = self.index(h) {
            let o = &mut self.grid[i];
            let was_empty = o.is_empty();
            o.military = unit;
            if was_empty && !o.is_empty() {
                self.occupied.push(i);
            }
        }
    }
}

fn occupancy(state: &GameState) -> Occupancy {
    let mut occ = Occupancy::new(&state.map);
    occ.rebuild(state);
    occ
}

/// Among alive, unpinned claimants of one owner for a tile in the same movement round, pick the
/// unit that advances first. On a barbarian camp, a military Scout enters only if no other
/// eligible military unit of that owner can; within each group, the lowest unit ID goes first.
pub(super) fn same_owner_entrant(
    state: &GameState,
    to: Hex,
    military: bool,
    rivals: &[UnitId],
    pinned: &BTreeSet<UnitId>,
) -> Option<UnitId> {
    let is_camp = military
        && state
            .barbarians
            .as_ref()
            .is_some_and(|b| b.camp_at(to).is_some());
    rivals
        .iter()
        .copied()
        .filter(|r| !pinned.contains(r))
        .min_by_key(|r| (is_camp && state.units[r].kind == UnitKind::Scout, *r))
}

/// Phase 3: movement rounds until nobody steps.
pub fn resolve_movement(state: &mut GameState, events: &mut Vec<Event>) {
    let mut threats = super::units::sleeping_threats(state);
    resolve_movement_with_paths(
        state,
        &BTreeMap::new(),
        &BTreeSet::new(),
        &mut threats,
        None,
        Vec::new(),
        events,
    );
}

pub fn resolve_movement_with_paths(
    state: &mut GameState,
    paths: &BTreeMap<UnitId, Vec<Hex>>,
    awaiting_war: &BTreeSet<UnitId>,
    threats: &mut super::units::SleepThreats,
    turn_start: Option<&BTreeMap<UnitId, Hex>>,
    held: Vec<battle::HeldShot>,
    events: &mut Vec<Event>,
) {
    resolve_movement_with_standby(
        state,
        paths,
        awaiting_war,
        threats,
        turn_start,
        held,
        &BTreeMap::new(),
        true,
        events,
    );
}

/// `resolve_movement_with_paths` with this turn's standby units: units bought this turn that
/// appeared beside their city because its garrison held the tile (`rules::bought_standby`).
/// In every movement round in which an enemy attacks that city's tile, each one is relief for
/// it exactly as if it had been ordered to step in (`reserves`); otherwise it stays put.
/// `remember` records what each player sees on the way (`visibility::update_explored`); only a
/// playout nobody looks at afterwards goes without (`rules::play_tactical_turn`).
#[allow(clippy::too_many_arguments)]
pub fn resolve_movement_with_standby(
    state: &mut GameState,
    paths: &BTreeMap<UnitId, Vec<Hex>>,
    awaiting_war: &BTreeSet<UnitId>,
    threats: &mut super::units::SleepThreats,
    turn_start: Option<&BTreeMap<UnitId, Hex>>,
    held: Vec<battle::HeldShot>,
    standby: &BTreeMap<UnitId, CityId>,
    remember: bool,
    events: &mut Vec<Event>,
) {
    resolve_movement_with_standby_dirty(
        state,
        paths,
        awaiting_war,
        threats,
        turn_start.map(TurnStart::BTree),
        held,
        standby,
        remember,
        true,
        events,
    );
}

type ReservationBucket = ((PlayerId, bool), Vec<(usize, bool)>);

#[derive(Default)]
struct RoundScratch {
    movers: Vec<UnitId>,
    staying: Vec<UnitId>,
    clearing: Vec<UnitId>,
    intents: FlatMap<UnitId, Intent>,
    reservations: Vec<ReservationBucket>,
    claimants: Vec<(Hex, bool, UnitId)>,
    fights: Vec<Fight>,
    attackers: Vec<UnitId>,
    ok: FlatMap<UnitId, Option<UnitId>>,
    succeeded: Vec<UnitId>,
    waiting: Vec<UnitId>,
    behind_attack: Vec<UnitId>,
    failed_buf: Vec<UnitId>,
    civilians: Vec<(Hex, UnitId)>,
}

impl RoundScratch {
    fn clear_reservations(&mut self) {
        for (_, tiles) in &mut self.reservations {
            tiles.clear();
        }
    }

    #[inline]
    fn reserved_slot_index(&mut self, key: (PlayerId, bool)) -> usize {
        if let Some(pos) = self.reservations.iter().position(|(k, _)| *k == key) {
            pos
        } else {
            self.reservations.push((key, Vec::new()));
            self.reservations.len() - 1
        }
    }
}

#[inline]
fn claimant_slice(
    claimants: &[(Hex, bool, UnitId)],
    tile: Hex,
    military: bool,
) -> &[(Hex, bool, UnitId)] {
    let start = claimants.partition_point(|&(h, m, _)| (h, m) < (tile, military));
    let mut end = start;
    while end < claimants.len() && claimants[end].0 == tile && claimants[end].1 == military {
        end += 1;
    }
    &claimants[start..end]
}

#[inline]
fn has_claimant_group(claimants: &[(Hex, bool, UnitId)], tile: Hex, military: bool) -> bool {
    let start = claimants.partition_point(|&(h, m, _)| (h, m) < (tile, military));
    start < claimants.len() && claimants[start].0 == tile && claimants[start].1 == military
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_movement_with_standby_dirty(
    state: &mut GameState,
    paths: &BTreeMap<UnitId, Vec<Hex>>,
    awaiting_war: &BTreeSet<UnitId>,
    threats: &mut super::units::SleepThreats,
    turn_start: Option<TurnStart<'_>>,
    mut held: Vec<battle::HeldShot>,
    standby: &BTreeMap<UnitId, CityId>,
    remember: bool,
    initial_public_dirty: bool,
    events: &mut Vec<Event>,
) {
    let fallback: FlatMap<UnitId, Hex>;
    let turn_start = match turn_start {
        Some(ts) => ts,
        None => {
            fallback = state.units.values().map(|u| (u.id, u.pos)).collect();
            TurnStart::Flat(&fallback)
        }
    };
    let mut stopped = BTreeSet::new();
    let mut support = CitySupport::default();
    let mut round = 0u64;
    let mut pursuit = start_pursuits(state, awaiting_war, &turn_start, &mut stopped, events);
    // A move onto a city of a team declared on this turn holds until War opens its borders.
    for id in awaiting_war {
        if state
            .units
            .get(id)
            .is_some_and(|u| u.attack_target.is_none() && u.goto.is_some())
        {
            stopped.insert(*id);
        }
    }
    // Manual moves, including constrained routes: checked for no progress below.
    let starts: FlatMap<UnitId, Hex> = state
        .units
        .values()
        .filter(|u| u.goto.is_some_and(|g| g != u.pos) && !paths.contains_key(&u.id))
        .map(|u| (u.id, u.pos))
        .collect();
    let first_event = events.len();
    if !threats.is_empty() {
        super::units::wake_threatened_sleepers(state, threats, events);
    }
    struct MovementScratch {
        occ: Occupancy,
        borders: MovementBorderCache,
        routing: RoundRouting,
        round: RoundScratch,
    }
    thread_local! {
        static SCRATCH: std::cell::RefCell<MovementScratch> = std::cell::RefCell::new(MovementScratch {
            occ: Occupancy::empty(),
            borders: MovementBorderCache::default(),
            routing: RoundRouting::default(),
            round: RoundScratch::default(),
        });
    }
    SCRATCH.with(|cell| {
        let mut s = cell.borrow_mut();
        let MovementScratch {
            occ,
            borders,
            routing,
            round: rs,
        } = &mut *s;
        occ.prepare(&state.map);
        borders.reset_for_turn();
        let mut prev_seen: Option<BTreeMap<TeamId, crate::bitset::BitSet>> = None;
        loop {
            aim_pursuits(state, &pursuit, &mut stopped, &events[first_event..]);
            let Some(seen) = movement_round_cached(
                state,
                round,
                paths,
                &mut stopped,
                &mut pursuit,
                &mut held,
                standby,
                &mut support,
                occ,
                borders,
                routing,
                rs,
                prev_seen.as_ref(),
                remember,
                initial_public_dirty,
                events,
            ) else {
                break;
            };
            if !threats.is_empty() {
                super::units::wake_threatened_sleepers_with_sight(
                    state,
                    threats,
                    seen.as_ref(),
                    events,
                );
            }
            if remember {
                prev_seen = seen;
            }
            round += 1;
        }
    });
    for (_, step, reason) in support.waiting.into_values() {
        events.push(step.blocked(reason));
    }
    // Held shots whose city nobody came in to defend land on it as before.
    battle::release_held_shots(state, &held, events);
    finish_pursuits(state, &pursuit, first_event, events);
    end_engaged_orders(state, &pursuit.engaged);
    stop_blocked_moves(state, &starts, first_event, events);
    // A blocked auto-explore route stays automated: next turn plans again from where it stopped.
    for id in paths.keys() {
        if let Some(u) = state.units.get_mut(id) {
            u.goto = None;
        }
    }
}

/// This turn's melee attacks on units (`Unit::attack_target`). Normally the attack follows the
/// unit: each round a pursuer's goto is re-aimed at its target, out of sight too for a horse
/// (#4642). A distant melee attack on a pre-Modern horse keeps its original aim; if the horse
/// moves, the attack ends. Every round still resolves from one snapshot, so an attacker that starts a round adjacent pins its target (contact pins) and
/// nobody gains from unit ids or seats. The order lasts this turn only (G18): whether it
/// attacked, lost its target or could not reach it, it ends when movement is over, except
/// while it waits for a War declared this turn.
#[derive(Default)]
struct Pursuit {
    /// Pursuer -> (target, the target's position when movement began).
    chasing: BTreeMap<UnitId, (UnitId, Hex)>,
    /// Distant melee attacks on pre-Modern horses keep aiming at the horse's turn-start tile.
    outrider: BTreeSet<UnitId>,
    /// Pre-Modern mounted units charging a target reachable at turn start (Harrying): if the
    /// target retreats, they may pursue past normal moves until they overtake and strike it.
    harrying: BTreeSet<UnitId>,
    /// Tiles visited by each harrying pursuer this turn, guaranteeing loop termination.
    harrying_visited: BTreeMap<UnitId, BTreeSet<Hex>>,
    /// Pursuers holding for a War declared this turn.
    awaiting: BTreeSet<UnitId>,
    /// Pursuer -> the tile where it fought its target.
    fought: BTreeMap<UnitId, Hex>,
    /// Pursuer -> the hostile escort screening its civilian target, when it steps in to fight it.
    screening: BTreeMap<UnitId, UnitId>,
    /// Pursuers that fought the escort screening their target, whether or not the escort fell:
    /// the battle explains why the order stopped.
    fought_escort: BTreeSet<UnitId>,
    /// The city or peak that stopped each pursuit. A fleeing target
    /// might leave it again before the end of movement.
    sheltered: BTreeMap<UnitId, Hex>,
    /// Surviving units that attacked this turn (including meeting participants and assaults on
    /// an ungarrisoned 0-HP city). Their order ends after movement: one attack per order, never
    /// a standing re-attack (G18, rules 121).
    engaged: BTreeSet<UnitId>,
    /// Horse-mounted pursuers: they keep chasing a target that leaves sight (#4642).
    chases: BTreeMap<UnitId, Chase>,
    /// A blocked pursuit can name a tile seen only during movement. Hold the event until
    /// finish_pursuits knows what the team can still see.
    blocked: BTreeMap<UnitId, Event>,
}

/// Where a mounted pursuer set off, and its target when movement began.
struct Chase {
    from: Hex,
    target_owner: PlayerId,
    target_kind: UnitKind,
}

/// One attack per order (G18, rules 121): every surviving unit that attacked drops its
/// destination, route and attack target after movement completes (so a winner that cleared its
/// tile still finishes advancing in the same round) and returns to the order queue.
fn end_engaged_orders(state: &mut GameState, engaged: &BTreeSet<UnitId>) {
    for id in engaged {
        if let Some(u) = state.units.get_mut(id) {
            u.goto = None;
            u.path.clear();
            u.path_stop_on_block = false;
            u.attack_target = None;
        }
    }
}

fn team_sees(
    state: &GameState,
    cache: &mut BTreeMap<TeamId, crate::bitset::BitSet>,
    player: PlayerId,
    unit_pos: Option<Hex>,
    h: Hex,
) -> bool {
    let team = state.team_of(player);
    if let Some(seen) = cache.get(&team) {
        return state.map.index(h).is_some_and(|i| seen.get(i));
    }
    if visibility::quick_unit_sees(state, unit_pos, team, h) {
        return true;
    }
    let seen = cache
        .entry(team)
        .or_insert_with(|| visibility::visible_tiles(state, team));
    state.map.index(h).is_some_and(|i| seen.get(i))
}

fn end_pursuit(state: &mut GameState, unit: UnitId) {
    let u = state.units.get_mut(&unit).expect("pursuer");
    u.attack_target = None;
    u.goto = None;
    u.path.clear();
    u.path_stop_on_block = false;
}

/// The target is gone (destroyed, or captured by our side): the order is void, not merely
/// finished, so the unit asks for new orders.
fn void_pursuit(state: &mut GameState, unit: UnitId) {
    end_pursuit(state, unit);
    state.units.get_mut(&unit).expect("pursuer").needs_orders = true;
}

fn aim_at(state: &mut GameState, unit: UnitId, at: Hex) {
    let u = state.units.get_mut(&unit).expect("pursuer");
    if u.goto != Some(at) {
        u.goto = Some(at);
        u.path.clear();
        u.path_stop_on_block = false;
    }
}

/// MoveBlocked reason for an attacker held in place because the only way round the enemies in
/// front of it leads away from its target (`next_step`). It keeps its order and needs orders.
pub const ENEMIES_IN_THE_WAY: &str = "enemies block the way to its target";

/// The enemy an attack order on `at` goes for when its first target is gone: a visible hostile
/// unit there, military before civilian, then the lowest id (as `units::explicit_attack_target`
/// picks). None when the tile holds a city (that is an attack on the city) or nothing hostile.
fn next_target_on(state: &GameState, player: PlayerId, at: Hex) -> Option<UnitId> {
    if state
        .cities
        .values()
        .any(|c| c.pos == at && !state.same_team(player, c.owner))
    {
        return None;
    }
    let seen = visibility::visible_tiles(state, state.team_of(player));
    if !state.map.index(at).is_some_and(|i| seen.get(i)) {
        return None;
    }
    state
        .units
        .values()
        .filter(|u| u.pos == at && hostile(state, player, u.owner))
        .min_by_key(|u| (!is_military(u.kind), u.id))
        .map(|u| u.id)
}

fn inaccessible_peak(state: &GameState, owner: PlayerId, at: Hex) -> bool {
    state
        .map
        .get(at)
        .is_some_and(|t| t.terrain == Terrain::Mountains)
        && !state.can_cross_mountains(owner)
}

/// Only a hostile military unit can make an otherwise impassable peak a legal endpoint.
fn peak_attack(state: &GameState, occ: &Occupancy, u: &Unit, at: Hex) -> bool {
    inaccessible_peak(state, u.owner, at)
        && is_military(u.kind)
        && occ
            .at(at)
            .military
            .is_some_and(|id| hostile(state, u.owner, state.units[&id].owner))
}

/// True if `id` can reach `at` this turn from its turn-start position and moves, routing
/// around hostile/neutral units and cities (the target tile `at` itself is allowed).
fn can_reach_at_turn_start(state: &GameState, occ: &Occupancy, id: UnitId, at: Hex) -> bool {
    let u = &state.units[&id];
    if u.moves_left <= 0 || u.pos == at {
        return false;
    }
    let owner = u.owner;
    let max_moves = state.unit_moves_of(u);
    let open = |h: Hex| {
        state
            .map
            .get(h)
            .is_some_and(|t| state.passage_allowed(owner, u.kind, t.owner))
    };
    let in_closed = !open(u.pos);
    let exits = in_closed.then(|| exits_from(state, owner));
    let avoid = |h: Hex| -> bool {
        if h == at {
            return false;
        }
        let o = occ.at(h);
        if o.is_empty() {
            return false;
        }
        if o.city.is_some_and(|c| {
            let co = state.cities[&c].owner;
            !state.same_team(owner, co) && !state.allied(co, owner)
        }) {
            return true;
        }
        [o.military, o.civilian].into_iter().flatten().any(|v| {
            let uo = state.units[&v].owner;
            !state.same_team(owner, uo) && !state.allied(owner, uo)
        })
    };
    let attack_only = peak_attack(state, occ, u, at);
    let cost = |a, b| {
        if attack_only && b == at {
            state.mountain_attack_cost(u, a, b)
        } else {
            state.unit_edge_cost(u, a, b)
        }
    };
    let Some(route) = path::find_path_by_step(&state.map, u.pos, at, |a, b| {
        if avoid(b) {
            return None;
        }
        if !path::border_step(&state.map, a, b, open, exits.as_deref()) {
            return None;
        }
        cost(a, b)
    }) else {
        return false;
    };
    path::path_turns_by_step(
        &route,
        |a, b| cost(a, b).expect("path cost"),
        (u.pos, u.moves_left, max_moves),
        |_| false,
        |_| false,
    ) == 1
}

/// True when a pre-Modern mounted unit is actively Harrying: it started a melee charge on a
/// target it could reach at turn start, and that target has retreated from its turn-start tile.
fn is_harrying_active(state: &GameState, pursuit: &Pursuit, id: UnitId) -> bool {
    if !pursuit.harrying.contains(&id) {
        return false;
    }
    let Some(&(target, start_pos)) = pursuit.chasing.get(&id) else {
        return false;
    };
    let Some(u) = state.units.get(&id) else {
        return false;
    };
    // A target that is gone counts as fled: a horse that slowed down would tell of its death.
    u.attack_target == Some(target) && state.units.get(&target).is_none_or(|t| t.pos != start_pos)
}

fn start_pursuits(
    state: &mut GameState,
    awaiting_war: &BTreeSet<UnitId>,
    turn_start: &TurnStart<'_>,
    stopped: &mut BTreeSet<UnitId>,
    events: &mut Vec<Event>,
) -> Pursuit {
    let mut p = Pursuit::default();
    let ids: Vec<UnitId> = state
        .units
        .values()
        .filter(|u| u.attack_target.is_some())
        .map(|u| u.id)
        .collect();
    let mut sight = BTreeMap::new();
    let mut occ_start: Option<Occupancy> = None;
    for id in ids {
        let u = &state.units[&id];
        let (owner, target) = (u.owner, u.attack_target.expect("target"));
        let target = if state.units.contains_key(&target) {
            target
        } else if let Some(next) = u.goto.and_then(|at| {
            let peak = inaccessible_peak(state, owner, at);
            if peak && !turn_start.contains_key(&target) {
                return None;
            }
            next_target_on(state, owner, at)
                .filter(|next| !peak || is_military(state.units[next].kind))
        }) {
            // The target died before movement (ranged fire): the attack goes on against the next
            // enemy on that tile, the one the order would have picked had it stood alone (Sam,
            // 2026-11-21, turn 75: a Keshig's Horseman target fell to a shot and the Settler
            // beside it walked away).
            state.units.get_mut(&id).expect("pursuer").attack_target = Some(next);
            next
        } else {
            target
        };
        let u = &state.units[&id];
        let Some(t) = state.units.get(&target).filter(|_| u.goto.is_some()) else {
            // The target died this turn before movement (ranged fire) and nothing hostile is left
            // on its tile: the attack becomes a move onto that tile, as a winner takes the tile
            // (rules 94: a Musketman sent at a camp's guard that a shot killed first still clears
            // the camp). A target already gone at turn start (a pursuit kept over a turn while
            // War waited) voids the order, and a charge on a unit never becomes an attack on a
            // city founded on its tile.
            // On a peak, neither the surviving civilian nor the empty hex
            // inherits the attack of a unit that cannot advance.
            if let Some(at) = u.goto.filter(|&h| inaccessible_peak(state, owner, h)) {
                if turn_start.contains_key(&target) {
                    events.push(Event::MoveBlocked {
                        unit: id,
                        owner,
                        at: u.pos,
                        toward: at,
                        reason: "The defender fell. Only Swiss units can enter Mountains.".into(),
                    });
                }
                void_pursuit(state, id);
                continue;
            }
            let moves_in = turn_start.contains_key(&target)
                && u.goto.is_some_and(|at| {
                    !state
                        .cities
                        .values()
                        .any(|c| c.pos == at && !state.same_team(owner, c.owner))
                });
            if moves_in {
                state.units.get_mut(&id).expect("pursuer").attack_target = None;
            } else {
                void_pursuit(state, id);
            }
            continue;
        };
        let escapes = if let (Some(a), Some(d)) = (turn_start.get(&id), turn_start.get(&target)) {
            crate::combat::outrider_blocks(u.kind, t.kind, a.distance(*d))
        } else {
            false
        };
        let (at, target_owner, target_kind) = (t.pos, t.owner, t.kind);
        let horse_mounted = data::is_horse_mounted(u.kind);
        let start_hex = u.pos;
        if escapes {
            p.outrider.insert(id);
        }
        if !hostile(state, owner, target_owner) {
            if awaiting_war.contains(&id) {
                p.awaiting.insert(id);
                stopped.insert(id);
                aim_at(state, id, at);
            } else {
                // No War after all: an ordinary move, which never attacks a peaceful unit.
                state.units.get_mut(&id).expect("unit").attack_target = None;
            }
            continue;
        }
        if horse_mounted || team_sees(state, &mut sight, owner, Some(start_hex), at) {
            aim_at(state, id, at);
            if horse_mounted {
                p.chases.insert(
                    id,
                    Chase {
                        from: start_hex,
                        target_owner,
                        target_kind,
                    },
                );
                let occ = occ_start.get_or_insert_with(|| occupancy(state));
                if can_reach_at_turn_start(state, occ, id, at) {
                    p.harrying.insert(id);
                    p.harrying_visited.entry(id).or_default().insert(start_hex);
                }
            }
        } else {
            stopped.insert(id);
        }
        p.chasing.insert(id, (target, at));
    }
    p
}

/// True when `player`'s team took part in the last battle of `target`, which is gone: they know
/// that it fell.
fn fell_to_team(state: &GameState, player: PlayerId, target: UnitId, events: &[Event]) -> bool {
    events
        .iter()
        .rev()
        .find_map(|e| match e {
            Event::Battle {
                attacker,
                attacker_owner,
                defender,
                ..
            } => {
                let (struck, defender_owner) = match defender {
                    crate::events::Defender::Unit { unit, owner, .. } => (Some(*unit), *owner),
                    crate::events::Defender::City { owner, .. } => (None, *owner),
                };
                (struck == Some(target) || *attacker == target).then(|| {
                    state.same_team(player, *attacker_owner)
                        || state.same_team(player, defender_owner)
                })
            }
            _ => None,
        })
        .unwrap_or(false)
}

/// Before each round: aim pursuers at their target's current tile. A horse keeps after a target
/// that left its team's sight (#4642); any other pursuer stops (reported at the end).
fn aim_pursuits(
    state: &mut GameState,
    p: &Pursuit,
    stopped: &mut BTreeSet<UnitId>,
    events: &[Event],
) {
    let mut sight = BTreeMap::new();
    for (&id, &(target, _)) in &p.chasing {
        let Some(u) = state.units.get(&id) else {
            continue;
        };
        if stopped.contains(&id) || u.attack_target != Some(target) {
            continue;
        }
        let owner = u.owner;
        let u_pos = u.pos;
        if p.outrider.contains(&id) {
            if state
                .units
                .get(&target)
                .is_some_and(|t| t.pos != p.chasing[&id].1)
            {
                stopped.insert(id);
            }
            continue;
        }
        // Destroyed, or a civilian target already captured by our side: the order is done.
        match state
            .units
            .get(&target)
            .filter(|t| !state.same_team(owner, t.owner))
            .map(|t| t.pos)
        {
            None if !state.units.contains_key(&target)
                && !fell_to_team(state, owner, target, events) =>
            {
                // Horses keep riding toward the last tile. Other pursuers stop, but
                // clearing their destination early would send friends on a detour.
                if !p.chases.contains_key(&id) {
                    let fell = events.iter().rev().find_map(|e| match e {
                        Event::UnitDestroyed { unit, at, .. } if *unit == target => Some(*at),
                        _ => None,
                    });
                    if fell.is_some_and(|at| team_sees(state, &mut sight, owner, Some(u_pos), at)) {
                        end_pursuit(state, id);
                    } else {
                        stopped.insert(id);
                    }
                }
            }
            None => end_pursuit(state, id),
            Some(at)
                if p.chases.contains_key(&id)
                    || team_sees(state, &mut sight, owner, Some(u_pos), at) =>
            {
                aim_at(state, id, at)
            }
            Some(_) => {
                stopped.insert(id);
            }
        }
    }
}

/// After movement: report every pursuit and end it. Only a pursuer waiting for War stays
/// aimed at its target, to attack on War's first turn.
fn finish_pursuits(
    state: &mut GameState,
    p: &Pursuit,
    first_event: usize,
    events: &mut Vec<Event>,
) {
    let mut sight = BTreeMap::new();
    let mut entries: Vec<(UnitId, Option<(UnitId, Hex)>)> =
        p.chasing.iter().map(|(u, c)| (*u, Some(*c))).collect();
    entries.extend(p.awaiting.iter().map(|u| (*u, None)));
    for (id, chase) in entries {
        let Some(u) = state.units.get(&id) else {
            continue;
        };
        let (owner, at) = (u.owner, u.pos);
        let Some(target) = chase.map(|c| c.0).or(u.attack_target) else {
            continue;
        };
        let start = chase.map(|c| c.1);
        let target_now = state.units.get(&target).map(|t| (t.owner, t.kind, t.pos));
        // A destroyed target may have been the attacker in its last battle.
        let who = target_now.map(|t| (t.0, t.1)).or_else(|| {
            events[first_event..].iter().rev().find_map(|e| match e {
                Event::UnitDestroyed {
                    unit,
                    owner,
                    unit_kind,
                    ..
                } if *unit == target => Some((*owner, *unit_kind)),
                Event::Battle {
                    defender:
                        crate::events::Defender::Unit {
                            unit,
                            owner,
                            unit_kind,
                        },
                    ..
                } if *unit == target => Some((*owner, *unit_kind)),
                _ => None,
            })
        });
        let report = |events: &mut Vec<Event>, outcome, target_at| {
            let identity = match outcome {
                PursuitOutcome::LostSight | PursuitOutcome::ChasedOutOfSight => p
                    .chases
                    .get(&id)
                    .map(|c| (c.target_owner, c.target_kind))
                    .or(who),
                _ => who,
            };
            if let Some((target_owner, target_kind)) = identity {
                events.push(Event::AttackPursuit {
                    unit: id,
                    owner,
                    at,
                    target,
                    target_owner,
                    target_kind,
                    target_at,
                    outcome,
                });
            }
        };
        let fought = p.fought.get(&id).copied();
        if fought.is_some() && fought != start {
            report(events, PursuitOutcome::Attacked, fought);
        }
        let out_of_sight = match target_now {
            Some((_, _, pos)) => !team_sees(state, &mut sight, owner, Some(at), pos),
            // Orders waiting for war have not begun a pursuit.
            None => chase.is_some() && !fell_to_team(state, owner, target, &events[first_event..]),
        };
        // A missing report or an extra order prompt would reveal an unseen death.
        // visible_events drops the report if the team saw another empire kill the target.
        if out_of_sight {
            end_pursuit(state, id);
            if fought.is_none() && !p.fought_escort.contains(&id) {
                let outcome = if p.chases.get(&id).is_some_and(|c| c.from != at) {
                    PursuitOutcome::ChasedOutOfSight
                } else {
                    PursuitOutcome::LostSight
                };
                report(events, outcome, None);
            }
            continue;
        }
        let Some((_, _, target_pos)) = target_now.filter(|t| !state.same_team(owner, t.0)) else {
            void_pursuit(state, id);
            continue;
        };
        // A spotter may have moved on, even if the target stayed put. The pursuer always
        // sees adjacent tiles. Otherwise name only the target's visible final tile.
        let (told, withheld) = match p.blocked.get(&id) {
            Some(Event::MoveBlocked { toward, .. })
                if *toward != target_pos && at.distance(*toward) > 1 =>
            {
                (None, true)
            }
            why => (why, false),
        };
        events.extend(told.cloned());
        if state.units[&id].attack_target != Some(target) && !withheld {
            // Ended by movement itself (no route left): its MoveBlocked explains.
            continue;
        }
        if p.outrider.contains(&id) && start.is_some_and(|h| h != target_pos) {
            let (target_owner, target_kind, _) = target_now.expect("escaping target");
            let target_faction = state.player(target_owner).faction;
            let name = state
                .setup
                .rule_experiments
                .unit_name(target_faction, target_kind);
            let adjective = crate::data::faction_adjective(target_faction);
            let attacker_name = state
                .setup
                .rule_experiments
                .unit_name(state.player(owner).faction, state.units[&id].kind);
            end_pursuit(state, id);
            events.push(Event::MoveBlocked {
                unit: id,
                owner,
                at,
                toward: start.expect("Outrider target tile"),
                reason: format!(
                    "The {adjective} {name} rode away before your {attacker_name} reached it."
                ),
            });
            continue;
        }
        if p.awaiting.contains(&id) {
            aim_at(state, id, target_pos);
            report(events, PursuitOutcome::AwaitingWar, Some(target_pos));
            continue;
        }
        // One turn, one attack (G18): the order never carries over to another turn.
        end_pursuit(state, id);
        if fought.is_none()
            && !p.fought_escort.contains(&id)
            && p.sheltered.get(&id) == Some(&target_pos)
            && inaccessible_peak(state, owner, target_pos)
        {
            events.push(Event::MoveBlocked {
                unit: id,
                owner,
                at,
                toward: target_pos,
                reason: "The Settler took shelter in the Mountains. Only Swiss units can enter."
                    .into(),
            });
            continue;
        }
        if fought.is_none()
            && p.sheltered.get(&id) == Some(&target_pos)
            && state
                .city_at(target_pos)
                .is_some_and(|c| !state.same_team(owner, c.owner))
        {
            let (target_owner, target_kind, _) = target_now.expect("sheltered target");
            let target_faction = state.player(target_owner).faction;
            let name = state
                .setup
                .rule_experiments
                .unit_name(target_faction, target_kind);
            let adjective = crate::data::faction_adjective(target_faction);
            let attacker_name = state
                .setup
                .rule_experiments
                .unit_name(state.player(owner).faction, state.units[&id].kind);
            events.push(Event::MoveBlocked {
                unit: id,
                owner,
                at,
                toward: target_pos,
                reason: format!(
                    "The {adjective} {name} took shelter in a city before your {attacker_name} reached it."
                ),
            });
            continue;
        }
        // A pursuer that fought the escort screening its target: the battle explains the stop.
        if fought.is_none() && !p.fought_escort.contains(&id) {
            let outcome = if Some(target_pos) != start {
                PursuitOutcome::Followed
            } else {
                PursuitOutcome::OutOfReach
            };
            report(events, outcome, Some(target_pos));
        }
    }
}

/// Turns a move may make no progress before it stops and the unit asks for new orders.
pub const MOVE_BLOCKED_STOP_TURNS: u8 = 2;

/// A move whose next step stayed blocked (a peaceful foreign unit, a parked unit, anything it
/// cannot enter) for `MOVE_BLOCKED_STOP_TURNS` consecutive turns stops, says what blocks it,
/// and returns the unit to its owner's decision cycle instead of waiting silently forever.
fn stop_blocked_moves(
    state: &mut GameState,
    starts: &FlatMap<UnitId, Hex>,
    first_event: usize,
    events: &mut Vec<Event>,
) {
    let mut blocked: FlatMap<UnitId, Hex> = FlatMap::new();
    for e in &events[first_event..] {
        if let Event::MoveBlocked {
            unit,
            toward,
            reason,
            ..
        } = e
            && reason != CITY_HELD
            && reason != SUPPORT_CUT
        {
            blocked.insert(*unit, *toward);
        }
    }
    if blocked.is_empty() {
        for u in state.units.values_mut() {
            if u.blocked_turns != 0 {
                u.blocked_turns = 0;
            }
        }
        return;
    }
    let ids: Vec<UnitId> = state.units.keys().copied().collect();
    for id in ids {
        let u = &state.units[&id];
        let stuck = starts.get(&id) == Some(&u.pos) && u.goto.is_some();
        let Some(&toward) = blocked.get(&id).filter(|_| stuck) else {
            if u.blocked_turns != 0 {
                state.units.get_mut(&id).expect("unit").blocked_turns = 0;
            }
            continue;
        };
        let turns = u.blocked_turns.saturating_add(1);
        if turns < MOVE_BLOCKED_STOP_TURNS {
            state.units.get_mut(&id).expect("unit").blocked_turns = turns;
            continue;
        }
        let (owner, at) = (u.owner, u.pos);
        let (col, row) = toward.to_offset();
        let blocker = state
            .units
            .values()
            .filter(|b| b.pos == toward && b.id != id)
            .min_by_key(|b| (b.owner == owner, b.id));
        let what = match blocker {
            Some(b) => {
                let p = state.player(b.owner);
                format!(
                    "blocked by {}'s {} at {col},{row}",
                    p.name,
                    state.setup.rule_experiments.unit_name(p.faction, b.kind)
                )
            }
            None => format!("blocked at {col},{row}"),
        };
        let u = state.units.get_mut(&id).expect("unit");
        u.goto = None;
        u.path.clear();
        u.path_stop_on_block = false;
        u.blocked_turns = 0;
        u.attack_target = None;
        u.needs_orders = true;
        events.push(Event::MoveBlocked {
            unit: id,
            owner,
            at,
            toward,
            reason: format!("{MOVE_STOPPED_PREFIX}{what}"),
        });
    }
}

/// Reason prefix of a MoveBlocked event for a tile held by a unit of a team at Peace with the
/// mover; the rest names it ("AI 5's Scout"). The client headlines it, never hides it.
pub const PEACE_BLOCK_PREFIX: &str = "at Peace: ";

/// MoveBlocked reason for a unit refused by its city's capture rule.
const RANGED_CAPTURE: &str = "Ranged units can't capture cities; move a melee unit in";

/// Why a step into a friend's tile failed, naming the friend ("P0's Spearman"); the client
/// says "your Spearman" to its owner. A friend that stays is crossed in a hop (`path::hop`),
/// so this reports a move that would end on one (the goto is its tile) and a friend that
/// failed to move out of a chain.
fn stayed_reason(state: &GameState, friend: UnitId, fought: bool) -> String {
    let b = &state.units[&friend];
    let p = state.player(b.owner);
    let why = if fought {
        "stayed to attack"
    } else {
        "did not move"
    };
    format!(
        "{FRIEND_BLOCK_PREFIX}{}'s {}, which {why}",
        p.name,
        state.setup.rule_experiments.unit_name(p.faction, b.kind)
    )
}

/// Reason prefix of a MoveBlocked event for a step into a friend's tile that the friend did
/// not leave; the rest names it ("P0's Spearman, which stayed to attack").
pub const FRIEND_BLOCK_PREFIX: &str = "blocked by ";

/// Reason prefix of the MoveBlocked event that stops a move (the client headlines it).
pub const MOVE_STOPPED_PREFIX: &str = "move stopped after 2 blocked turns: ";

/// Movers attacking from their tile this round, split in two (issue 892).
///
/// `staying`: a melee unit whose goto is an adjacent hostile unit or city attacks from where it
/// stands and advances only if the defender dies or steps away, which nobody can count on; a
/// civilian whose goto is an adjacent hostile tile is blocked. Their tiles can be passed through
/// but not ended on (`path::hop`), and a route never lands on a hostile goal from beyond one
/// (`path::crossing_faults`).
///
/// `clearing`: a melee attack on an adjacent enemy unit that is sure to clear the tile
/// (`sure_to_clear`: it kills even on its worst roll and survives the defender's best one). Its
/// tile is planned as a free tile: a friend behind it routes straight through and steps in as it
/// advances (the step depends on it, module doc step 5), and stays put if it does not.
fn attacking_in_place(
    state: &GameState,
    occ: &Occupancy,
    movers: &[UnitId],
    staying: &mut Vec<UnitId>,
    clearing: &mut Vec<UnitId>,
) {
    staying.clear();
    clearing.clear();
    for &id in movers {
        let u = &state.units[&id];
        let Some(goto) = u.goto.filter(|g| g.distance(u.pos) == 1) else {
            continue;
        };
        let o = occ.at(goto);
        if o.is_empty() {
            continue;
        }
        let hostile_unit = |v: &UnitId| hostile(state, u.owner, state.units[v].owner);
        let hostile_city = o
            .city
            .is_some_and(|c| hostile(state, u.owner, state.cities[&c].owner));
        let is_attacking = hostile_city
            || o.military.iter().any(hostile_unit)
            || (!is_military(u.kind) && o.civilian.iter().any(hostile_unit));
        if is_attacking {
            if sure_to_clear(state, occ, id) {
                clearing.push(id);
            } else {
                staying.push(id);
            }
        }
    }
}

/// Whether `id`'s melee attack this round is sure to leave its own tile free (issue 892): its
/// goto holds an enemy military unit (a city still at HP never counts) that it kills while the
/// defender's return blow cannot kill it. Combat is exact (rules 103), so this is the attack
/// forecast's own answer (a 100% kill chance with a 0% loss chance), and the route a player is
/// shown is the route resolution plans.
fn sure_to_clear(state: &GameState, occ: &Occupancy, id: UnitId) -> bool {
    let u = &state.units[&id];
    if !is_military(u.kind)
        || !data::attacks_in_melee(u.kind)
        || u.goto.is_some_and(|h| inaccessible_peak(state, u.owner, h))
    {
        return false;
    }
    let Some(o) = u.goto.map(|g| occ.at(g)).filter(|o| !o.is_empty()) else {
        return false;
    };
    if o.city
        .is_some_and(|c| hostile(state, u.owner, state.cities[&c].owner) && state.cities[&c].hp > 0)
    {
        return false;
    }
    let Some(d) = o
        .military
        .filter(|d| hostile(state, u.owner, state.units[d].owner))
    else {
        return false;
    };
    let f = battle::plan_fight_on(state, id, Target::Unit(d), FightKind::Melee, false);
    let (att, def) = (f.attacker_strength.total, f.defender_strength.total);
    combat::damage(att, def, combat::ROLL_MIN) >= state.units[&d].hp
        && combat::damage(def, att, combat::ROLL_MAX) < u.hp
}

/// The tile of each mover attacking an adjacent enemy unit from it this round (staying or
/// clearing), with its owner. A confirmed route whose next step is such a tile keeps it: the
/// step waits on the attack (module doc step 5) and never turns into a detour the player did
/// not plan (issue 892).
fn fill_charging_tiles(
    state: &GameState,
    occ: &Occupancy,
    attackers: impl Iterator<Item = UnitId>,
    out: &mut Vec<(Hex, PlayerId)>,
) {
    out.clear();
    for id in attackers {
        let u = &state.units[&id];
        let Some(goto) = u.goto else { continue };
        let o = occ.at(goto);
        if o.is_empty() {
            continue;
        }
        let city_up = o.city.is_some_and(|c| {
            hostile(state, u.owner, state.cities[&c].owner) && state.cities[&c].hp > 0
        });
        let enemy = o
            .military
            .is_some_and(|d| hostile(state, u.owner, state.units[&d].owner));
        if is_military(u.kind) && enemy && !city_up {
            if let Some(entry) = out.iter_mut().find(|(h, _)| *h == u.pos) {
                entry.1 = u.owner;
            } else {
                out.push((u.pos, u.owner));
            }
        }
    }
}

const BIT_AVOID: u8 = 1 << 0;
const BIT_PASSABLE_CITY: u8 = 1 << 1;
const BIT_PASSABLE_FRIEND: u8 = 1 << 2;
const BIT_LEAVING: u8 = 1 << 3;
const BIT_WAITING: u8 = 1 << 4;
const BIT_OPEN: u8 = 1 << 5;
const BIT_HOSTILE: u8 = 1 << 6;
/// Dynamic-flag mask of the 6 bits in `RoundRouting::flags` read by `route_around_friends`.
const ROUTE_FLAG_MASK: u8 =
    BIT_AVOID | BIT_PASSABLE_CITY | BIT_PASSABLE_FRIEND | BIT_LEAVING | BIT_WAITING | BIT_OPEN;
/// Soft-reservation bit packed into the free bit 6 of the per-tile dynamic route byte.
const ROUTE_BIT_SOFT: u8 = 1 << 6;

const ROUTE_CACHE_BUCKETS: usize = 1024;
const ROUTE_CACHE_WAYS: usize = 4;

struct RouteCacheEntry {
    key: u64,
    /// `(tile_idx, dyn_flag_byte)` for every tile whose dynamic flags/reservations were read.
    read_tiles: Vec<(u8, u8)>,
    route: Option<Vec<Hex>>,
}

/// Thread-local read-set memo for `route_around_friends` on small arenas (<= 256 tiles).
/// Invalidated automatically whenever static `(width, height, has_roads, tile_info)` changes.
struct ArenaRouteCache {
    width: i32,
    height: i32,
    has_roads: bool,
    tile_info: Vec<u16>,
    buckets: Vec<[Option<RouteCacheEntry>; ROUTE_CACHE_WAYS]>,
    next_way: Vec<u8>,
}

impl ArenaRouteCache {
    fn new() -> Self {
        Self {
            width: 0,
            height: 0,
            has_roads: false,
            tile_info: Vec::new(),
            buckets: (0..ROUTE_CACHE_BUCKETS)
                .map(|_| std::array::from_fn(|_| None))
                .collect(),
            next_way: vec![0; ROUTE_CACHE_BUCKETS],
        }
    }

    fn sync_static(&mut self, width: i32, height: i32, has_roads: bool, tile_info: &[u16]) {
        if self.width != width
            || self.height != height
            || self.has_roads != has_roads
            || self.tile_info.as_slice() != tile_info
        {
            self.width = width;
            self.height = height;
            self.has_roads = has_roads;
            self.tile_info.clear();
            self.tile_info.extend_from_slice(tile_info);
            for b in &mut self.buckets {
                *b = std::array::from_fn(|_| None);
            }
            self.next_way.fill(0);
        }
    }

    #[inline]
    fn bucket_idx(key: u64) -> usize {
        // SplitMix64 finalizer for low-collision bucket indexing.
        let mut z = key.wrapping_mul(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((z ^ (z >> 31)) as usize) & (ROUTE_CACHE_BUCKETS - 1)
    }

    fn lookup(&self, key: u64, dyn_flags: &[u8]) -> Option<Option<Vec<Hex>>> {
        let b = Self::bucket_idx(key);
        for entry in self.buckets[b].iter().flatten() {
            if entry.key == key
                && entry
                    .read_tiles
                    .iter()
                    .all(|&(idx, expected)| dyn_flags[idx as usize] == expected)
            {
                return Some(entry.route.clone());
            }
        }
        None
    }

    fn insert(&mut self, key: u64, read_mask: [u64; 4], dyn_flags: &[u8], route: Option<Vec<Hex>>) {
        let b = Self::bucket_idx(key);
        let mut read_tiles = Vec::with_capacity(
            (read_mask[0].count_ones()
                + read_mask[1].count_ones()
                + read_mask[2].count_ones()
                + read_mask[3].count_ones()) as usize,
        );
        for (w, &word_init) in read_mask.iter().enumerate() {
            let mut word = word_init;
            while word != 0 {
                let bit = word.trailing_zeros() as usize;
                word &= word - 1;
                let idx = w * 64 + bit;
                if idx < dyn_flags.len() {
                    read_tiles.push((idx as u8, dyn_flags[idx]));
                }
            }
        }
        let way = self.next_way[b] as usize;
        self.next_way[b] = ((way + 1) % ROUTE_CACHE_WAYS) as u8;
        self.buckets[b][way] = Some(RouteCacheEntry {
            key,
            read_tiles,
            route,
        });
    }
}

thread_local! {
    static ARENA_ROUTE_CACHE: std::cell::RefCell<ArenaRouteCache> =
        std::cell::RefCell::new(ArenaRouteCache::new());
}

const TILE_ROAD: u16 = 1 << 6;
const TILE_COAST: u16 = 1 << 7;
const TILE_ROUGH: u16 = 1 << 8;
const TILE_COST_SHIFT: u32 = 9;
// The cached cost occupies three bits. Ocean is water with a second research gate.
const TILE_OCEAN: u16 = 1 << (TILE_COST_SHIFT + 3);

const OCC_MOVER: u8 = 1 << 0;
const OCC_STAYING: u8 = 1 << 1;
const OCC_CLEARING: u8 = 1 << 2;
const OCC_GOTO: u8 = 1 << 3;

#[derive(Clone, Copy)]
struct RoundOcc {
    idx: usize,
    city_owner: Option<PlayerId>,
    mil_owner: Option<PlayerId>,
    mil_bits: u8,
    civ_owner: Option<PlayerId>,
    civ_bits: u8,
}

const REL_SAME: u8 = 1;
const REL_ALLIED: u8 = 2;
const REL_HOSTILE: u8 = 4;

impl RoundOcc {
    /// What this tile is to a mover of the `military` layer, given its relation (`REL_*`) to
    /// each owner. The one statement of who blocks a route and who may be passed.
    #[inline(always)]
    fn bits_for(self, military: bool, rel: impl Fn(PlayerId) -> u8) -> u8 {
        let mut bit = 0u8;
        if let Some(co) = self.city_owner {
            let r = rel(co);
            if (r & REL_HOSTILE) != 0 {
                bit |= BIT_AVOID | BIT_HOSTILE;
            } else if (r & REL_ALLIED) != 0 {
                bit |= BIT_PASSABLE_CITY;
            } else if (r & REL_SAME) == 0 {
                bit |= BIT_AVOID;
            }
        }
        if let Some(mo) = self.mil_owner {
            let r = rel(mo);
            if (r & REL_HOSTILE) != 0 {
                bit |= BIT_AVOID | BIT_HOSTILE;
            } else if (r & (REL_SAME | REL_ALLIED)) == 0 {
                bit |= BIT_AVOID;
            }
        }
        if let Some(co) = self.civ_owner {
            let r = rel(co);
            if (r & REL_HOSTILE) != 0 {
                bit |= BIT_AVOID | BIT_HOSTILE;
            } else if (r & (REL_SAME | REL_ALLIED)) == 0 {
                bit |= BIT_AVOID;
            }
        }
        let (same_layer_owner, layer_bits) = if military {
            (self.mil_owner, self.mil_bits)
        } else {
            (self.civ_owner, self.civ_bits)
        };
        if let Some(fo) = same_layer_owner {
            let r = rel(fo);
            if (r & (REL_SAME | REL_ALLIED)) != 0 {
                let same_team = (r & REL_SAME) != 0;
                let allied = (r & REL_ALLIED) != 0;
                let is_mover = (layer_bits & OCC_MOVER) != 0;
                let is_staying = (layer_bits & OCC_STAYING) != 0;
                if allied || !is_mover || is_staying {
                    bit |= BIT_PASSABLE_FRIEND;
                }
                // A friend sure to clear its tile is no risk: plan it as a free tile.
                if is_mover && !is_staying && same_team && (layer_bits & OCC_CLEARING) == 0 {
                    bit |= BIT_LEAVING;
                }
                if !is_mover && (layer_bits & OCC_GOTO) != 0 && same_team {
                    bit |= BIT_WAITING;
                }
            }
        }
        bit
    }
}

/// Border-open bitmaps, compact L1 tile-info words (river mask + road/coast/rough + base cost),
/// and egress distance tables cached across movement rounds within one turn. Invalidated
/// whenever a round captures/burns a city or explores a ruin (which can claim territory).
#[derive(Default)]
struct MovementBorderCache {
    open_flags: BTreeMap<PlayerId, Vec<u8>>,
    exits: BTreeMap<PlayerId, Vec<i32>>,
    tile_info: Vec<u16>,
}

impl MovementBorderCache {
    fn clear(&mut self) {
        self.open_flags.clear();
        self.exits.clear();
    }

    fn reset_for_turn(&mut self) {
        self.open_flags.clear();
        self.exits.clear();
        self.tile_info.clear();
    }

    fn ensure_tile_info(&mut self, state: &GameState) {
        let map = &state.map;
        if self.tile_info.len() == map.len() {
            return;
        }
        self.tile_info.clear();
        self.tile_info.reserve(map.len());
        self.tile_info.extend((0..map.len()).map(|i| {
            let t = &map.tiles[i];
            let cost = map.move_cost_at(i).unwrap_or(0).clamp(0, 7) as u16;
            let mut bits = u16::from(t.river & 0x3f) | (cost << TILE_COST_SHIFT);
            if t.is_road() {
                bits |= TILE_ROAD;
            }
            if state.setup.rule_experiments.embarked_on(t.terrain) {
                bits |= TILE_COAST;
                if t.terrain == Terrain::Ocean {
                    bits |= TILE_OCEAN;
                }
            } else if matches!(t.terrain, Terrain::Hills | Terrain::Forest) {
                bits |= TILE_ROUGH;
            }
            bits
        }));
    }

    fn open_flags_for(&mut self, state: &GameState, owner: PlayerId) -> &[u8] {
        self.open_flags.entry(owner).or_insert_with(|| {
            let n_players = state.players.len();
            let open_by_owner: Vec<bool> = (0..n_players)
                .map(|i| state.passage_allowed(owner, UnitKind::Scout, Some(PlayerId(i as u8))))
                .collect();
            let barb_open =
                state.passage_allowed(owner, UnitKind::Scout, Some(PlayerId::BARBARIAN));
            if barb_open && open_by_owner.iter().all(|&o| o) {
                return vec![BIT_OPEN; state.map.len()];
            }
            let mut flags = vec![0u8; state.map.len()];
            for (f, tile) in flags.iter_mut().zip(&state.map.tiles) {
                let open = match tile.owner {
                    None => true,
                    Some(p) if (p.0 as usize) < n_players => open_by_owner[p.0 as usize],
                    Some(p) => state.passage_allowed(owner, UnitKind::Scout, Some(p)),
                };
                if open {
                    *f = BIT_OPEN;
                }
            }
            flags
        })
    }

    fn exits_for(&mut self, state: &GameState, owner: PlayerId) -> &[i32] {
        self.exits
            .entry(owner)
            .or_insert_with(|| exits_from(state, owner))
    }
}

/// Lazily cached per-round routing tables shared across every mover of the same `(owner, military)`.
#[derive(Default)]
struct RoundRouting {
    flags: Vec<((PlayerId, bool), Vec<u8>)>,
    /// Recycled `Vec<u8>` flag buffers kept across movement rounds so 1.5KB buffers are reused
    /// instead of allocated and freed every round.
    pool: Vec<Vec<u8>>,
    /// Per-owner team/ally/hostile lookup table cached across `(owner, true/false)` this round.
    rels: Vec<(PlayerId, [u8; 256])>,
    /// Pre-tagged occupied tiles for this round (built once from `Occupancy` + `movers`/
    /// `staying`/`clearing` so `flags_for` does zero `FlatMap`/`BTreeSet` lookups).
    occ: Vec<RoundOcc>,
    /// Attackers held this round because the only way round the enemies in front of them
    /// leads away from their target (`next_step`).
    held: Vec<UnitId>,
    /// `fill_charging_tiles`.
    charging: Vec<(Hex, PlayerId)>,
}

impl RoundRouting {
    fn reset(
        &mut self,
        state: &GameState,
        occ: &Occupancy,
        movers: &[UnitId],
        staying: &[UnitId],
        clearing: &[UnitId],
    ) {
        for (_, buf) in self.flags.drain(..) {
            self.pool.push(buf);
        }
        self.rels.clear();
        self.occ.clear();
        self.occ.reserve(occ.occupied.len());
        let tag_unit = |id: UnitId| -> (PlayerId, u8) {
            let u = &state.units[&id];
            let mut bits = 0u8;
            if movers.binary_search(&id).is_ok() {
                bits |= OCC_MOVER;
            }
            if !staying.is_empty() && staying.binary_search(&id).is_ok() {
                bits |= OCC_STAYING;
            }
            if !clearing.is_empty() && clearing.binary_search(&id).is_ok() {
                bits |= OCC_CLEARING;
            }
            if u.goto.is_some() {
                bits |= OCC_GOTO;
            }
            (u.owner, bits)
        };
        for &i in &occ.occupied {
            let o = occ.grid[i];
            let city_owner = o.city.map(|c| state.cities[&c].owner);
            let (mil_owner, mil_bits) = match o.military {
                Some(v) => {
                    let (owner, bits) = tag_unit(v);
                    (Some(owner), bits)
                }
                None => (None, 0),
            };
            let (civ_owner, civ_bits) = match o.civilian {
                Some(v) => {
                    let (owner, bits) = tag_unit(v);
                    (Some(owner), bits)
                }
                None => (None, 0),
            };
            self.occ.push(RoundOcc {
                idx: i,
                city_owner,
                mil_owner,
                mil_bits,
                civ_owner,
                civ_bits,
            });
        }
        self.held.clear();
        fill_charging_tiles(
            state,
            occ,
            staying.iter().chain(clearing).copied(),
            &mut self.charging,
        );
    }

    #[inline]
    fn flags_slice(&self, owner: PlayerId, military: bool) -> &[u8] {
        self.flags
            .iter()
            .find(|&&(k, _)| k == (owner, military))
            .expect("routing flags populated")
            .1
            .as_slice()
    }

    fn flags_for(
        &mut self,
        state: &GameState,
        borders: &mut MovementBorderCache,
        owner: PlayerId,
        military: bool,
    ) -> &[u8] {
        let key = (owner, military);
        if let Some(pos) = self.flags.iter().position(|&(k, _)| k == key) {
            return self.flags[pos].1.as_slice();
        }
        let rel_idx = match self.rels.iter().position(|&(o, _)| o == owner) {
            Some(pos) => pos,
            None => {
                let mut rel = [0u8; 256];
                for p in &state.players {
                    let mut r = 0u8;
                    if state.same_team(owner, p.id) {
                        r |= REL_SAME;
                    } else if state.allied(owner, p.id) {
                        r |= REL_ALLIED;
                    }
                    if hostile(state, owner, p.id) {
                        r |= REL_HOSTILE;
                    }
                    rel[p.id.0 as usize] = r;
                }
                {
                    let b = PlayerId::BARBARIAN;
                    let mut r = 0u8;
                    if state.same_team(owner, b) {
                        r |= REL_SAME;
                    } else if state.allied(owner, b) {
                        r |= REL_ALLIED;
                    }
                    if hostile(state, owner, b) {
                        r |= REL_HOSTILE;
                    }
                    rel[b.0 as usize] = r;
                }
                self.rels.push((owner, rel));
                self.rels.len() - 1
            }
        };
        let rel = &self.rels[rel_idx].1;
        let open = borders.open_flags_for(state, owner);
        let mut flags = self.pool.pop().unwrap_or_default();
        flags.clear();
        flags.extend_from_slice(open);
        for &o in &self.occ {
            flags[o.idx] |= o.bits_for(military, |p| rel[p.0 as usize]);
        }
        self.flags.push((key, flags));
        self.flags.last().expect("pushed").1.as_slice()
    }
}

/// Route returned by `next_step`: avoids heap allocation on the common single-step path.
enum StepRoute {
    Single(Hex),
    Multi(Vec<Hex>),
}

impl StepRoute {
    #[inline]
    fn first(&self) -> Option<Hex> {
        match self {
            Self::Single(h) => Some(*h),
            Self::Multi(v) => v.first().copied(),
        }
    }

    #[inline]
    fn multi(&self) -> Option<&[Hex]> {
        match self {
            Self::Single(_) => None,
            Self::Multi(v) if v.len() > 1 => Some(v.as_slice()),
            Self::Multi(_) => None,
        }
    }
}

/// The route `u` declares this round (its first tile is this round's step), going round
/// hostiles, passing through friends that stay put and preferring free tiles over friends
/// that should leave (`path::route_around_friends`).
#[allow(clippy::too_many_arguments)]
fn next_step(
    state: &mut GameState,
    borders: &mut MovementBorderCache,
    routing: &mut RoundRouting,
    reserved: &[(usize, bool)],
    unit: UnitId,
    goto: Hex,
    harrying: bool,
    peak_endpoint: bool,
) -> Option<StepRoute> {
    let u = &state.units[&unit];
    let owner = u.owner;
    let military = is_military(u.kind);
    let pos = u.pos;
    let start_idx = state.map.index(pos)?;
    // Fast-path before building per-round routing flags or tile tables:
    // (a) a single-step confirmed path `u.path == [goto]` needs only open-border + edge passability;
    // (b) an adjacent 1-cost open step (or unbridged-river-free 2-cost rough land step with no
    //     embarked Coast shortcut) is the unique shortest route with zero interior tiles.
    if let Some(dir) = pos.direction_to(goto)
        && let Some(goto_idx) = state.map.index(goto)
    {
        let goto_tile = &state.map.tiles[goto_idx];
        if state.passage_allowed(owner, u.kind, goto_tile.owner)
            && let Some(direct_cost) = state.unit_edge_cost(u, pos, goto)
        {
            if u.path.len() == 1 && u.path[0] == goto {
                return Some(StepRoute::Single(goto));
            }
            if u.path.is_empty() && !u.path_stop_on_block {
                if direct_cost == 1 {
                    return Some(StepRoute::Single(goto));
                }
                if direct_cost == 2
                    && (state.map.tiles[start_idx].river & (1u8 << dir)) == 0
                    && !state
                        .setup
                        .rule_experiments
                        .embarked_on(state.map.tiles[start_idx].terrain)
                    && goto_tile.terrain.move_cost() == Some(2)
                    && !goto_tile.is_road()
                    && (!state.can_embark_coast(owner)
                        || !goto.neighbors().into_iter().any(|nb| {
                            state.map.get(nb).is_some_and(|t| {
                                state.setup.rule_experiments.embarked_on(t.terrain)
                            })
                        }))
                {
                    return Some(StepRoute::Single(goto));
                }
            }
        }
    }
    let railways = state.knows_railways(owner);
    let max_moves = state.unit_moves_of(u);
    let moves_left = if harrying {
        u.moves_left.max(max_moves)
    } else {
        u.moves_left
    };
    let is_chariot = state.is_chariot_archer(u);
    let ignores_rough = state.ignores_rough_terrain(u);

    // Pre-extract lower-id friend reservations on the 6 adjacent tiles (avoiding BTreeMap lookups
    // inside A*). `false` = hard wall, `true` = soft pass-through wait.
    let mut hard_buf = [usize::MAX; 6];
    let mut hard_len = 0usize;
    let mut soft_buf = [usize::MAX; 6];
    let mut soft_len = 0usize;
    if !reserved.is_empty() {
        let mut nb_idxs = [usize::MAX; 6];
        let mut nb_len = 0usize;
        for nb in pos.neighbors() {
            if let Some(ni) = state.map.index(nb) {
                nb_idxs[nb_len] = ni;
                nb_len += 1;
            }
        }
        let nb_slice = &nb_idxs[..nb_len];
        for &(ti, pass_through) in reserved {
            if nb_slice.contains(&ti) {
                if pass_through {
                    soft_buf[soft_len] = ti;
                    soft_len += 1;
                } else {
                    hard_buf[hard_len] = ti;
                    hard_len += 1;
                }
            }
        }
    }
    let reserved_hard = &hard_buf[..hard_len];
    let reserved_soft = &soft_buf[..soft_len];

    borders.ensure_tile_info(state);
    let in_closed = (routing.flags_for(state, borders, owner, military)[start_idx] & BIT_OPEN) == 0;
    if in_closed {
        let _ = borders.exits_for(state, owner);
    }
    let flags = routing.flags_slice(owner, military);
    let exits = in_closed.then(|| borders.exits[&owner].as_slice());
    let tile_info = borders.tile_info.as_slice();

    let avoid = |i: usize| -> bool { (flags[i] & BIT_AVOID) != 0 || reserved_hard.contains(&i) };
    let passable = |i: usize| -> bool {
        (flags[i] & BIT_PASSABLE_CITY) != 0
            || (i != start_idx && (flags[i] & BIT_PASSABLE_FRIEND) != 0)
    };
    let can_embark = state.can_embark_coast(owner);
    struct NextStepCost<'a> {
        state: &'a GameState,
        unit: &'a Unit,
        cross_mountains: bool,
        attack_peak: Option<usize>,
        flags: &'a [u8],
        exits: Option<&'a [i32]>,
        tile_info: &'a [u16],
        can_embark: bool,
        is_chariot: bool,
        ignores_rough: bool,
        max_moves: i32,
    }
    impl crate::path::IndexedCost for NextStepCost<'_> {
        #[inline(always)]
        fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
            let border_ok = (self.flags[bi] & BIT_OPEN) != 0
                || ((self.flags[ai] & BIT_OPEN) == 0 && self.exits.is_some_and(|d| d[bi] < d[ai]));
            if !border_ok {
                return None;
            }
            let tb = self.tile_info[bi];
            if self.can_embark
                && (tb & TILE_COAST) != 0
                && (tb & TILE_OCEAN == 0 || self.state.can_cross_ocean(self.unit.owner))
            {
                return Some(1);
            }
            let base = i32::from((tb >> TILE_COST_SHIFT) & 7);
            if base == 0 {
                // Impassable terrain is cached for all players. Price only Swiss
                // crossings and a hostile peak at the very end of a pursuit.
                let map = &self.state.map;
                if self.attack_peak == Some(bi) {
                    return self.state.mountain_attack_cost(
                        self.unit,
                        map.hex_at(ai),
                        map.hex_at(bi),
                    );
                }
                if self.cross_mountains && map.tiles[bi].terrain == Terrain::Mountains {
                    return self
                        .state
                        .unit_edge_cost(self.unit, map.hex_at(ai), map.hex_at(bi));
                }
                return None;
            }
            let ta = self.tile_info[ai];
            if (ta & TILE_COAST) != 0 {
                return Some(1);
            }
            let river =
                if (ta & (1u16 << dir)) != 0 && ((ta & TILE_ROAD) == 0 || (tb & TILE_ROAD) == 0) {
                    crate::rivers::RIVER_CROSSING_MOVE_COST
                } else {
                    0
                };
            Some(if self.is_chariot {
                data::chariot_step_cost(base, self.max_moves) + river
            } else if self.ignores_rough && (tb & TILE_ROUGH) != 0 {
                1 + river
            } else {
                base + river
            })
        }
    }
    let step_cost = NextStepCost {
        state,
        unit: u,
        cross_mountains: state.can_cross_mountains(owner),
        attack_peak: if peak_endpoint {
            state.map.index(goto)
        } else {
            None
        },
        flags,
        exits,
        tile_info,
        can_embark,
        is_chariot,
        ignores_rough,
        max_moves,
    };
    use crate::path::IndexedCost;

    let charging_friend = military
        && !routing.charging.is_empty()
        && u.path.first().is_some_and(|step| {
            routing
                .charging
                .iter()
                .find(|(h, _)| h == step)
                .is_some_and(|(_, o)| state.same_team(owner, *o))
        });
    if u.path.last() == Some(&goto)
        && let Some(&step) = u.path.first()
        && let Some(step_dir) = pos.direction_to(step)
        && let Some(step_idx) = state.map.index(step)
        && step_cost.edge_cost(start_idx, step_idx, step_dir).is_some()
        && (step == goto || !avoid(step_idx))
        // A confirmed step across friends needs a landing it can pay for; else it is repathed,
        // except a step into a friend attacking an enemy unit from that tile: it waits on the
        // attack and never becomes a detour (issue 892).
        && (step == goto
            || charging_friend
            || !passable(step_idx)
            || path::crossing_faults_with_bonus(
                &u.path,
                pos,
                |a, b| {
                    let dir = a.direction_to(b)?;
                    state
                        .map
                        .index(a)
                        .zip(state.map.index(b))
                        .and_then(|(ai, bi)| step_cost.edge_cost(ai, bi, dir))
                },
                |h| state.map.index(h).is_some_and(avoid),
                |h| state.map.index(h).is_some_and(passable),
                max_moves,
                |h| state.map.turn_start_bonus(h, &state.setup.rule_experiments, railways),
            )
            .is_empty())
    {
        return Some(if step != goto && passable(step_idx) && !charging_friend {
            StepRoute::Multi(u.path.clone())
        } else {
            StepRoute::Single(step)
        });
    }
    if u.path_stop_on_block {
        return None;
    }
    // Fast-path: a direct 1-cost adjacent step is always the unique shortest path (same rule as
    // `path::route_around_friends_scaled_dir`) and skips both A* and heap allocation.
    if let Some(dir) = pos.direction_to(goto)
        && let Some(goto_idx) = state.map.index(goto)
        && step_cost.edge_cost(start_idx, goto_idx, dir) == Some(1)
    {
        state.units.get_mut(&unit).expect("mover").path.clear();
        return Some(StepRoute::Single(goto));
    }
    // An attack on a hostile city, or on a unit, never walks away from its target to go round
    // the enemies in front of it: the unit holds and keeps its order.
    let attacking = military
        && (u.attack_target.is_some()
            || state
                .city_at(goto)
                .is_some_and(|c| hostile(state, owner, c.owner)));
    let route = if tile_info.len() <= 256
        && exits.is_none()
        && step_cost.attack_peak.is_none()
        && !step_cost.cross_mountains
        && (0..=255).contains(&moves_left)
        && (0..=255).contains(&max_moves)
        && let Some(goto_idx) = state.map.index(goto)
    {
        let mut dyn_flags = [0u8; 256];
        let n = tile_info.len();
        for (dst, &f) in dyn_flags[..n].iter_mut().zip(flags) {
            *dst = f & ROUTE_FLAG_MASK;
        }
        for &hi in reserved_hard {
            dyn_flags[hi] |= BIT_AVOID;
        }
        for &si in reserved_soft {
            dyn_flags[si] |= ROUTE_BIT_SOFT;
        }
        let unit_bits = u64::from(can_embark)
            | (u64::from(is_chariot) << 1)
            | (u64::from(ignores_rough) << 2)
            | (u64::from(state.can_cross_ocean(owner)) << 3)
            | (u64::from(railways) << 4);
        let cache_key = (start_idx as u64)
            | ((goto_idx as u64) << 8)
            | ((moves_left as u64) << 16)
            | ((max_moves as u64) << 24)
            | (unit_bits << 32);

        let hit = ARENA_ROUTE_CACHE.with(|c| {
            let mut cache = c.borrow_mut();
            cache.sync_static(
                state.map.width,
                state.map.height,
                state.map.has_roads(),
                tile_info,
            );
            cache.lookup(cache_key, &dyn_flags[..n])
        });
        if let Some(cached) = hit {
            #[cfg(debug_assertions)]
            {
                let fresh = path::route_around_friends_on_grid_scaled_dir_cost(
                    state.map.width,
                    state.map.height,
                    state.map.has_roads(),
                    railways,
                    pos,
                    goto,
                    &step_cost,
                    |bi| {
                        let tb = tile_info[bi];
                        ((tb & TILE_ROAD) != 0, (tb & TILE_COAST) != 0)
                    },
                    avoid,
                    passable,
                    |i| (flags[i] & BIT_WAITING) != 0,
                    |i| i != start_idx && (flags[i] & BIT_LEAVING) != 0,
                    (moves_left, max_moves),
                    |i| reserved_soft.contains(&i),
                );
                debug_assert_eq!(cached, fresh, "ArenaRouteCache hit must match A*");
            }
            cached
        } else {
            let read_mask = std::cell::Cell::new([0u64; 4]);
            let mark = |i: usize| {
                let mut m = read_mask.get();
                m[i >> 6] |= 1u64 << (i & 63);
                read_mask.set(m);
            };
            struct TrackedCost<'a, F> {
                inner: &'a NextStepCost<'a>,
                mark: F,
            }
            impl<F: Fn(usize)> crate::path::IndexedCost for TrackedCost<'_, F> {
                #[inline(always)]
                fn edge_cost(&self, ai: usize, bi: usize, dir: usize) -> Option<i32> {
                    (self.mark)(bi);
                    self.inner.edge_cost(ai, bi, dir)
                }
            }
            let tracked = TrackedCost {
                inner: &step_cost,
                mark,
            };
            let fresh = path::route_around_friends_on_grid_scaled_dir_cost(
                state.map.width,
                state.map.height,
                state.map.has_roads(),
                railways,
                pos,
                goto,
                &tracked,
                |bi| {
                    let tb = tile_info[bi];
                    ((tb & TILE_ROAD) != 0, (tb & TILE_COAST) != 0)
                },
                |i| {
                    mark(i);
                    avoid(i)
                },
                |i| {
                    mark(i);
                    passable(i)
                },
                |i| {
                    mark(i);
                    (flags[i] & BIT_WAITING) != 0
                },
                |i| {
                    mark(i);
                    i != start_idx && (flags[i] & BIT_LEAVING) != 0
                },
                (moves_left, max_moves),
                |i| {
                    mark(i);
                    reserved_soft.contains(&i)
                },
            );
            ARENA_ROUTE_CACHE.with(|c| {
                c.borrow_mut()
                    .insert(cache_key, read_mask.get(), &dyn_flags[..n], fresh.clone());
            });
            fresh
        }
    } else {
        path::route_around_friends_on_grid_scaled_dir_cost(
            state.map.width,
            state.map.height,
            state.map.has_roads(),
            railways,
            pos,
            goto,
            &step_cost,
            |bi| {
                let tb = tile_info[bi];
                ((tb & TILE_ROAD) != 0, (tb & TILE_COAST) != 0)
            },
            avoid,
            passable,
            |i| (flags[i] & BIT_WAITING) != 0,
            |i| i != start_idx && (flags[i] & BIT_LEAVING) != 0,
            (moves_left, max_moves),
            |i| reserved_soft.contains(&i),
        )
    };
    let closer = pos.distance(goto);
    let held = attacking
        && route
            .as_ref()
            .and_then(|r| r.first())
            .is_some_and(|step| step.distance(goto) > closer)
        && pos.neighbors().into_iter().enumerate().any(|(d, nb)| {
            nb.distance(goto) < closer
                && state.map.index(nb).is_some_and(|ni| {
                    flags[ni] & BIT_HOSTILE != 0 && step_cost.edge_cost(start_idx, ni, d).is_some()
                })
        });
    // A blocked confirmation becomes an ordinary goto, including across save/load.
    state.units.get_mut(&unit).expect("mover").path.clear();
    if held {
        if !routing.held.contains(&unit) {
            routing.held.push(unit);
        }
        return None;
    }
    route.map(StepRoute::Multi)
}

pub struct ExitPlan {
    pub path: Vec<Hex>,
    pub keep_route: bool,
}

/// The front of a withdrawing column can still be marching home after
/// crossing the border. An interrupted or finished route leaves a blocker.
pub(super) fn continuing_outside(view: &PlayerView, u: &UnitView) -> bool {
    u.owner == view.me
        && !u.needs_orders
        && u.goto.is_some_and(|to| to != u.pos)
        && view
            .tile(u.pos)
            .is_some_and(|t| view.passage_allowed(u.owner, u.kind, t.owner))
}

/// Plan the front of a column first. A following unit can aim for a
/// departing friend's tile. Ordinary simultaneous movement decides collisions.
pub fn exit_plans(view: &PlayerView) -> BTreeMap<UnitId, ExitPlan> {
    let mut plans: BTreeMap<UnitId, ExitPlan> = BTreeMap::new();
    let open = |h| {
        view.tile(h)
            .is_some_and(|t| view.passage_allowed(view.me, UnitKind::Scout, t.owner))
    };
    let mut column: Vec<_> = view
        .units
        .iter()
        .filter(|u| u.owner == view.me && !u.owner.is_barbarian() && !open(u.pos))
        .collect();
    if column.len() > 1 {
        let map = view.tiles.terrain_map(view.width, view.height);
        let dist = view.exit_distances(map, open);
        column.sort_by_key(|u| (map.index(u.pos).map_or(i32::MAX, |i| dist[i]), u.id));
    }
    for u in column {
        let gone = |o: &UnitView| {
            plans.get(&o.id).is_some_and(|p| !p.path.is_empty()) || continuing_outside(view, o)
        };
        let saved = u
            .goto
            .and_then(|to| {
                if u.path.is_empty() {
                    view.movement_path(u.owner, u.kind, u.pos, to)
                } else {
                    Some(u.path.clone())
                }
            })
            .and_then(|path| first_landing(view, u, &path, gone));
        let keep_route = saved.is_some();
        let path = saved.unwrap_or_else(|| {
            let goal = |h| view.tile(h).is_some_and(|t| t.explored) && open(h);
            find_walk(view, u, goal, gone, Walk::Exit)
                .and_then(|ts| ts.into_iter().next())
                .unwrap_or_default()
        });
        plans.insert(u.id, ExitPlan { path, keep_route });
    }
    plans
}

/// Can this exact route reach a legal stop this turn? Include as much
/// of the route as fits before the next turn for the owner's preview.
pub(super) fn first_landing(
    view: &PlayerView,
    u: &UnitView,
    path: &[Hex],
    gone: impl Fn(&UnitView) -> bool,
) -> Option<Vec<Hex>> {
    find_walk(view, u, |_| false, gone, Walk::FirstLanding(path))?
        .into_iter()
        .next()
}

enum Walk<'a> {
    ToGoal,
    Exit,
    FirstLanding(&'a [Hex]),
}

/// The quickest way for `u` to end a move on a tile where `goal` holds, as the tiles it enters on
/// each turn, or None if no row of legal moves gets there. Everyone else stands still, except
/// `gone` units, which count as moved away. It plays the rules above over what `view` knows:
/// tiles (`RoundOcc::bits_for`), step costs, borders, crossings and each turn's starting moves.
/// A lone hostile civilian may be captured, which ends the turn; nothing else is attacked. An
/// unexplored tile can only be the goal, priced at one move.
pub fn quickest_way(
    view: &PlayerView,
    u: &UnitView,
    goal: impl Fn(Hex) -> bool,
    gone: impl Fn(&UnitView) -> bool,
) -> Option<Vec<Vec<Hex>>> {
    find_walk(view, u, goal, gone, Walk::ToGoal)
}

fn find_walk(
    view: &PlayerView,
    u: &UnitView,
    goal: impl Fn(Hex) -> bool,
    gone: impl Fn(&UnitView) -> bool,
    walk: Walk<'_>,
) -> Option<Vec<Vec<Hex>>> {
    let map = view.tiles.terrain_map(view.width, view.height);
    let open = |h: Hex| {
        view.tile(h)
            .is_some_and(|t| view.passage_allowed(u.owner, u.kind, t.owner))
    };
    let exits = (!open(u.pos)).then(|| view.exit_distances_for(map, u.owner, open));
    let rel = |p: PlayerId| {
        let hostile = if view.at_war(u.owner, p) {
            REL_HOSTILE
        } else {
            0
        };
        hostile
            | if view.same_team(u.owner, p) {
                REL_SAME
            } else if view.allied(u.owner, p) {
                REL_ALLIED
            } else {
                0
            }
    };
    let mut occupied: BTreeMap<Hex, RoundOcc> = BTreeMap::new();
    let empty = RoundOcc {
        idx: 0,
        city_owner: None,
        mil_owner: None,
        mil_bits: 0,
        civ_owner: None,
        civ_bits: 0,
    };
    for c in view.cities.iter() {
        occupied.entry(c.pos).or_insert(empty).city_owner = Some(c.owner);
    }
    for o in view.units.iter().filter(|o| o.id != u.id && !gone(o)) {
        let at = occupied.entry(o.pos).or_insert(empty);
        if o.military {
            at.mil_owner = Some(o.owner);
        } else {
            at.civ_owner = Some(o.owner);
        }
    }

    // (tile, moves left, crossing), cheapest first by (turn, steps). `crossing` is set on a tile it
    // may pass but not stop on: the moves it had over the most a crossing from its first tile may
    // cost (`path::crossing_faults_with_bonus`), which are back once it lands.
    type At = (Hex, i32, Option<i32>);
    let most = |h: Hex| view.next_turn_moves(u, h);
    let fresh = |h: Hex| (h, most(h), None);
    let start: At = fresh(u.pos);
    // Among equally quick exits of equal length, prefer the walk that
    // saves the fewest steps for later. Otherwise a five-step walk at two
    // moves a turn can spend just one move on the first turn.
    type Cost = (i32, i32, i32);
    let mut best: BTreeMap<At, (Cost, At)> = BTreeMap::from([(start, ((0, 0, 0), start))]);
    let mut queue = BinaryHeap::from([Reverse(((0, 0, 0), start))]);
    let mut landing = None;
    while let Some(Reverse((cost, here))) = queue.pop() {
        let (at, moves, crossing) = here;
        if cost > best[&here].0 {
            continue;
        }
        if at != u.pos && crossing.is_none() {
            if goal(at) {
                landing = Some(here);
                break;
            }
            // An exit may settle for partial progress. At
            // equal turn count the queue visits the longest walks last.
            if cost.0 == 0 && !matches!(walk, Walk::ToGoal) {
                landing = Some(here);
            }
        }
        let mut next = Vec::with_capacity(7);
        if crossing.is_none() && !matches!(walk, Walk::FirstLanding(_)) {
            next.push(((cost.0 + 1, cost.1, cost.2), fresh(at)));
        }
        for to in at.neighbors() {
            if let Walk::FirstLanding(path) = walk
                && path.get(cost.1 as usize) != Some(&to)
            {
                continue;
            }
            let price = match view.tile(to) {
                Some(t) if t.terrain.is_none() => goal(to).then_some(1),
                _ => view.unit_step_cost_from(u, at, to),
            };
            let border = || path::border_step(map, at, to, open, exits.as_deref());
            let Some(price) = price.filter(|_| border()) else {
                continue;
            };
            let tile = occupied.get(&to).copied().unwrap_or(empty);
            let bits = tile.bits_for(u.military, rel);
            // Never from closed land, and never as the landing of a crossing.
            let capture = u.military
                && crossing.is_none()
                && open(at)
                && bits & BIT_HOSTILE != 0
                && tile.city_owner.is_none()
                && tile.mil_owner.is_none();
            let pass = bits & (BIT_PASSABLE_CITY | BIT_PASSABLE_FRIEND) != 0;
            // A civilian can't stop on the tile of another team's soldier, an ally's included.
            let blocked = !u.military
                && !pass
                && (tile.mil_owner).is_some_and(|o| !view.same_team(u.owner, o));
            if bits & BIT_AVOID != 0 && !capture || blocked {
                continue;
            }
            let held = crossing.unwrap_or_else(|| match pass {
                true => (moves - most(at)).max(0),
                false => 0,
            });
            let moves = if crossing.is_none() {
                moves - held
            } else {
                moves
            };
            let pays = if pass || crossing.is_some() {
                moves >= price
            } else {
                can_step(moves, u.max_moves, price)
            };
            if pays {
                let left = (moves - price).max(0);
                let there = match (capture, pass) {
                    (true, _) => (to, 0, None),
                    (_, true) => (to, left, Some(held)),
                    _ => (to, left + held, None),
                };
                let later = i32::from(cost.0 > 0 && matches!(walk, Walk::Exit));
                next.push(((cost.0, cost.1 + 1, cost.2 + later), there));
            }
        }
        for (cost, there) in next {
            if best.get(&there).is_none_or(|b| cost < b.0) {
                best.insert(there, (cost, here));
                queue.push(Reverse((cost, there)));
            }
        }
    }
    let mut row: Vec<At> =
        std::iter::successors(Some(landing?), |s| (*s != start).then(|| best[s].1)).collect();
    row.reverse();
    let mut turns = vec![vec![]];
    for step in row.windows(2) {
        if step[0].0 == step[1].0 {
            turns.push(vec![]);
        } else {
            turns.last_mut().expect("a turn").push(step[1].0);
        }
    }
    Some(turns)
}

/// Only declared, affordable final steps can wait. Keep the original cost and
/// defer the block report until we know whether the unit actually stepped in.
#[derive(Default)]
struct CitySupport {
    waiting: BTreeMap<UnitId, (CityId, Intent, String)>,
    pooled_replies: BTreeSet<UnitId>,
}

impl Intent {
    fn blocked(self, reason: String) -> Event {
        Event::MoveBlocked {
            unit: self.unit,
            owner: self.owner,
            at: self.from,
            toward: self.to,
            reason,
        }
    }
}

fn besieged(
    state: &GameState,
    i: &Intent,
    intents: &FlatMap<UnitId, Intent>,
    held: &[battle::HeldShot],
) -> bool {
    intents.values().any(|j| {
        j.to == i.to
            && hostile(state, j.owner, i.owner)
            && matches!(j.step, Step::Attack(_) | Step::Meet(_))
    }) || held.iter().any(|h| {
        // The city a shot was held for can be gone by now (a Celtic capture razes it).
        state.cities.get(&h.city).is_some_and(|c| c.pos == i.to) && hostile(state, h.owner, i.owner)
    })
}

/// The relief of each city tile this round (user, 2026-10-04 and 2026-11-11): every
/// military unit of the city's owner stepping in (a plain move) while an enemy attacks that
/// tile this round, in the order they take over as its garrison: the one that can soak the most
/// of the attackers' hits first (`battle::soak`: HP weighed by its defence against them, not HP
/// alone; designer, 2026-11-15), then the lowest unit id. Owner only: allies get no priority. A unit under attack where it
/// stands takes the normal path. An enemy that meets the garrison coming out attacks the tile too. Order-independent: intents are keyed by unit id.
fn reserves(
    state: &GameState,
    intents: &FlatMap<UnitId, Intent>,
    occ: &Occupancy,
    held: &[battle::HeldShot],
) -> BTreeMap<Hex, Vec<UnitId>> {
    let mut out: BTreeMap<Hex, Vec<UnitId>> = BTreeMap::new();
    for i in intents.values() {
        let o = occ.at(i.to);
        if i.step != Step::Move
            || !i.military
            || o.military.is_some_and(|g| state.units[&g].owner != i.owner)
            || o.civilian
                .is_some_and(|c| hostile(state, i.owner, state.units[&c].owner))
            || !o.city.is_some_and(|c| state.cities[&c].owner == i.owner)
        {
            continue;
        }
        // A shot held for this fallen city besieges it too: whoever steps in is its target.
        let caught = intents
            .values()
            .any(|j| j.step == Step::Attack(Target::Unit(i.unit)));
        if !caught && besieged(state, i, intents, held) {
            out.entry(i.to).or_default().push(i.unit);
        }
    }
    for (tile, queue) in out.iter_mut() {
        let attackers: Vec<UnitId> = intents
            .values()
            .filter(|j| {
                j.to == *tile
                    && hostile(state, j.owner, state.units[&queue[0]].owner)
                    && matches!(j.step, Step::Attack(_) | Step::Meet(_))
            })
            .map(|j| j.unit)
            .collect();
        let terrain = state.map.get(*tile).map_or(Terrain::Plains, |t| t.terrain);
        queue.sort_by_key(|u| {
            (
                std::cmp::Reverse(battle::soak(state, *u, &attackers, terrain)),
                *u,
            )
        });
    }
    out
}

/// Can this garrison be out of its city once the round's fights are over? It steps away, or it
/// attacks out and nothing is left to keep it from advancing (Sam, 2026-12-31). Whether its step
/// succeeds is settled later, so whoever enters behind it depends on it.
fn may_leave(state: &GameState, intents: &FlatMap<UnitId, Intent>, garrison: UnitId) -> bool {
    let Some(i) = intents.get(&garrison).filter(|i| !i.attack_only) else {
        return false;
    };
    match i.step {
        Step::Move => true,
        Step::Attack(Target::Unit(v)) | Step::Meet(v) => {
            !state.units.contains_key(&v) || intents.get(&v).is_some_and(|j| j.step == Step::Move)
        }
        Step::Attack(Target::City(c)) => state.cities.get(&c).is_some_and(|c| c.hp == 0),
    }
}

/// Supporters cut off this round: units `reserves` would take, but that an enemy attacks where they
/// stand. They give no support, so they don't stop an enemy from taking the city either (#4604).
/// Into an empty city such a unit still meets the enemy there, and enters if no enemy can (#4787).
fn cut_supporters(
    state: &GameState,
    intents: &FlatMap<UnitId, Intent>,
    occ: &Occupancy,
) -> BTreeSet<UnitId> {
    intents
        .values()
        .filter_map(|j| match j.step {
            Step::Attack(Target::Unit(u)) => intents.get(&u),
            _ => None,
        })
        .filter(|i| {
            let o = occ.at(i.to);
            i.step == Step::Move
                && i.military
                && o.military.is_none_or(|g| state.units[&g].owner == i.owner)
                && o.city.is_some_and(|c| state.cities[&c].owner == i.owner)
        })
        .map(|i| i.unit)
        .collect()
}

/// A relief unit steps into its own city and becomes its garrison: it pays its step and emits
/// `UnitMoved` then `CityReinforced`.
fn enter_own_city(state: &mut GameState, i: Intent, city: CityId, events: &mut Vec<Event>) {
    let u = state.units.get_mut(&i.unit).expect("relief is alive");
    u.pos = i.to;
    if let Some(k) = u.path.iter().position(|h| *h == i.to) {
        // A hop across friends lands several tiles along the confirmed route.
        u.path.drain(..=k);
    } else {
        u.path.clear();
        u.path_stop_on_block = false;
    }
    u.moves_left = (u.moves_left - i.cost).max(0);
    u.fortify = 0;
    u.acted = true;
    if u.goto == Some(i.to) {
        u.goto = None;
    }
    let unit_kind = u.kind;
    events.push(Event::UnitMoved {
        unit: i.unit,
        owner: i.owner,
        from: i.from,
        to: i.to,
    });
    events.push(Event::CityReinforced {
        unit: i.unit,
        owner: i.owner,
        unit_kind,
        city,
        at: i.to,
    });
}

/// MoveBlocked reason for an enemy claimant of a city whose relief survived the assault.
const CITY_REINFORCED: &str = "the city was reinforced";
/// MoveBlocked reason for a step onto a tile an enemy also claims.
const CONTESTED: &str = "contested by an enemy";
/// MoveBlocked reason for a supporter that was attacked on its own tile while its city fell.
const SUPPORT_CUT: &str = "an enemy attack kept it out of the city";
/// MoveBlocked reason for a relief unit behind the one that holds its city.
pub const CITY_HELD: &str = "another of your units holds the city";

/// Rival assaults on one city (user, 2026-11-11, Lucerne; any rivals since 2026-11-14, Tara):
/// when military units of different permanent teams, at war with each other or not, all
/// claim a city tile whose defenders are gone, the side with the most force
/// (`battle::city_force`, summed over every unit of the side that moved onto the tile or
/// shot at it this turn; a side is one permanent team, so allies of other teams do not add up)
/// walks in, if it has a melee unit that can.
/// Sides without one count no less but cannot win. Returns the units of the winning side, or
/// the MoveBlocked reason for every claimant: for the losers, the winner and both forces. An
/// exact tie between the strongest sides is drawn by seed, turn and tile (Sam, 2026-11-22, rules
/// 51; it was a bounce for everyone), as on open ground (`settle_peaceful_contest`).
fn settle_by_force(
    state: &GameState,
    tile: Hex,
    force: &BTreeMap<UnitId, i32>,
    rivals: &[UnitId],
    pinned: &BTreeSet<UnitId>,
) -> (Vec<UnitId>, BTreeMap<UnitId, String>) {
    let owner = |u: &UnitId| state.units.get(u).map(|u| u.owner);
    let owners: BTreeSet<PlayerId> = force.keys().chain(rivals).filter_map(owner).collect();
    // Sides: players on one permanent team, merged to a fixpoint; keyed by the lowest id. Allies
    // and attackers at Peace with each other are separate sides.
    let mut side: BTreeMap<PlayerId, PlayerId> = owners.iter().map(|o| (*o, *o)).collect();
    loop {
        let mut changed = false;
        for a in &owners {
            for b in &owners {
                let m = side[a].min(side[b]);
                if state.same_team(*a, *b) && (side[a] != m || side[b] != m) {
                    side.insert(*a, m);
                    side.insert(*b, m);
                    changed = true;
                }
            }
        }
        if !changed {
            break;
        }
    }
    let mut total: BTreeMap<PlayerId, i32> = BTreeMap::new();
    // Each side is named after the owner of its strongest unit (ties: lowest unit id).
    let mut strongest: BTreeMap<PlayerId, (i32, std::cmp::Reverse<UnitId>, PlayerId)> =
        BTreeMap::new();
    for (u, f) in force {
        let Some(o) = owner(u) else { continue };
        *total.entry(side[&o]).or_default() += f;
        let e = strongest
            .entry(side[&o])
            .or_insert((*f, std::cmp::Reverse(*u), o));
        if (*f, std::cmp::Reverse(*u)) > (e.0, e.1) {
            *e = (*f, std::cmp::Reverse(*u), o);
        }
    }
    let force_of = |s: &PlayerId| total.get(s).copied().unwrap_or(0);
    let name = |s: &PlayerId| {
        let o = strongest.get(s).map_or(*s, |e| e.2);
        state.player(o).name.clone()
    };
    let candidates: Vec<PlayerId> = rivals
        .iter()
        .filter(|r| !pinned.contains(r) && data::attacks_in_melee(state.units[*r].kind))
        .map(|r| side[&state.units[r].owner])
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let mut reasons = BTreeMap::new();
    let Some(top) = candidates.iter().map(force_of).max() else {
        return (Vec::new(), reasons);
    };
    let tied: Vec<PlayerId> = candidates
        .iter()
        .copied()
        .filter(|s| force_of(s) == top)
        .collect();
    let best = draw_for_tile(state, tile, &tied);
    let mut winners = Vec::new();
    for r in rivals {
        let mine = side[&state.units[r].owner];
        if mine == best {
            winners.push(*r);
        } else if tied.contains(&mine) {
            reasons.insert(
                *r,
                format!(
                    "{} brought equal force ({top} each) and won the draw for the city",
                    name(&best)
                ),
            );
        } else {
            reasons.insert(
                *r,
                format!(
                    "{} took the city with force {} against your {}",
                    name(&best),
                    force_of(&best),
                    force_of(&mine)
                ),
            );
        }
    }
    (winners, reasons)
}

/// Reason prefix of a MoveBlocked event for a unit that lost a peaceful contest for a tile
/// (`settle_peaceful_contest`); the rest names the winner and both strengths ("Sparta's
/// Hoplite is stronger (25 against 15) and moved in"). The client headlines it.
pub const OUTMATCHED_PREFIX: &str = "outmatched: ";

/// Which of the sides tied for `tile` takes it: by lot, or the only one there is.
fn draw_for_tile<T: Ord + Copy>(state: &GameState, tile: Hex, tied: &[T]) -> T {
    if let [only] = tied {
        return *only;
    }
    let parts = [
        state.turn as u64,
        purpose::UNIT_CONTEST,
        tile.q as u64,
        tile.r as u64,
    ];
    crate::rng::seeded_order(state.dice_seed(), &parts, tied)[0]
}

/// A unit's strength in a peaceful contest for a tile: its meeting strength (combat strength
/// after damage, with no terrain or fortification). Civilians have none.
fn contest_strength(state: &GameState, u: &Unit) -> i32 {
    if !is_military(u.kind) {
        return 0;
    }
    let off = state.setup.rule_experiments.faction_rules_off;
    let faction = state.player(u.owner).faction;
    let made_by = state.made_by(u);
    let base = data::unit_stats_made_by_rules(off, faction, made_by, u.kind).strength;
    combat::unit_meeting_strength_for_rules(
        off,
        faction,
        made_by,
        u.kind,
        u.hp,
        super::promotion::level_for_rules(off, faction, u.xp),
    )
    .total
        + crate::handicap::strength_change(crate::handicap::of(state, u.owner).strength, base)
}

/// Units of empires that are not at war stepping onto the same tile in the same round (Sam,
/// 2026-11-22, a ruin both a Spartan and a weaker unit went for): nobody attacks, and the side
/// with the most combined strength moves in while every other side stays where it is. This is
/// the open-ground twin of `settle_by_force` at a fallen city (user, 2026-11-11 and 2026-11-14:
/// "the one with the most force walks in"): a side is one permanent team, so co-op partners add
/// up, and its force is the sum of `contest_strength` over its claimants of the tile. Inside the
/// winning side the usual claim rules apply. A side needs an unpinned claimant to win; pinned
/// units still add their strength. Equal best forces are drawn by seed, turn and tile, so no
/// seat is favoured (rules 50's seeded ties). Applies only when no two claimants are at war (a
/// war meeting is fought as before) and the tile has no city. Returns the MoveBlocked reason
/// for each unit that stays out.
fn settle_peaceful_contest(
    state: &GameState,
    tile: Hex,
    units: &[UnitId],
    pinned: &BTreeSet<UnitId>,
) -> BTreeMap<UnitId, String> {
    let mut out = BTreeMap::new();
    if units.len() < 2 {
        return out;
    }
    let owner = |u: &UnitId| state.units[u].owner;
    let team = |u: &UnitId| state.team_of(owner(u));
    let first_team = team(&units[0]);
    if units[1..].iter().all(|u| team(u) == first_team)
        || units
            .iter()
            .any(|a| units.iter().any(|b| hostile(state, owner(a), owner(b))))
    {
        return out;
    }
    let mut force: BTreeMap<TeamId, i32> = BTreeMap::new();
    let mut members: BTreeMap<TeamId, Vec<UnitId>> = BTreeMap::new();
    for u in units {
        *force.entry(team(u)).or_default() += contest_strength(state, &state.units[u]);
        members.entry(team(u)).or_default().push(*u);
    }
    let candidates: Vec<TeamId> = members
        .iter()
        .filter(|(_, us)| us.iter().any(|u| !pinned.contains(u)))
        .map(|(t, _)| *t)
        .collect();
    let Some(top) = candidates.iter().map(|t| force[t]).max() else {
        return out;
    };
    let tied: Vec<TeamId> = candidates
        .iter()
        .copied()
        .filter(|t| force[t] == top)
        .collect();
    let drawn = tied.len() > 1;
    let side = draw_for_tile(state, tile, &tied);
    // Name the winning side by its unit ("Sparta's Spartan Hoplite"), or by its strongest
    // unit's owner when several of its units add up ("Sparta's units").
    let winners = &members[&side];
    let lead = winners
        .iter()
        .max_by_key(|u| {
            (
                contest_strength(state, &state.units[*u]),
                std::cmp::Reverse(**u),
            )
        })
        .expect("a side has a claimant");
    let p = state.player(owner(lead));
    let (name, verb) = if winners.len() == 1 {
        (
            format!(
                "{}'s {}",
                p.name,
                state
                    .setup
                    .rule_experiments
                    .unit_name(p.faction, state.units[lead].kind)
            ),
            "is",
        )
    } else {
        (format!("{}'s units", p.name), "are")
    };
    for u in units {
        if team(u) == side {
            continue;
        }
        let mine = force[&team(u)];
        let why = if mine < top {
            format!("{name} {verb} stronger ({top} against {mine}) and moved in")
        } else if drawn && candidates.contains(&team(u)) {
            format!("{name} {verb} just as strong ({top} each) and won the draw to move in")
        } else {
            // A side as strong as the winner whose every claimant was pinned by an attack.
            format!("it was attacked, and {name} moved in")
        };
        out.insert(*u, format!("{OUTMATCHED_PREFIX}{why}"));
    }
    out
}

/// A MoveBlocked reason worth reporting for a unit that also fought this round: why its
/// fight did not take the city.
fn reported_after_a_fight(reason: &str) -> bool {
    reason == RANGED_CAPTURE
        || reason == CITY_REINFORCED
        || reason.contains(" took the city with force ")
        || reason.ends_with("and won the draw for the city")
}

#[cfg(test)]
#[allow(clippy::too_many_arguments)]
fn movement_round(
    state: &mut GameState,
    round: u64,
    paths: &BTreeMap<UnitId, Vec<Hex>>,
    stopped: &mut BTreeSet<UnitId>,
    pursuit: &mut Pursuit,
    held: &mut Vec<battle::HeldShot>,
    standby: &BTreeMap<UnitId, CityId>,
    events: &mut Vec<Event>,
) -> bool {
    let mut occ = Occupancy::new(&state.map);
    let mut borders = MovementBorderCache::default();
    let mut routing = RoundRouting::default();
    let mut rs = RoundScratch::default();
    movement_round_cached(
        state,
        round,
        paths,
        stopped,
        pursuit,
        held,
        standby,
        &mut CitySupport::default(),
        &mut occ,
        &mut borders,
        &mut routing,
        &mut rs,
        None,
        true,
        true,
        events,
    )
    .is_some()
}

/// One round. Returns `None` when nobody had a step to declare, otherwise `Some(seen)` where
/// `seen` carries each team's visibility bitset if any unit is sleeping (or when `remember` is
/// true, so the next movement round can update `tile_memory` incrementally).
#[allow(clippy::too_many_arguments)]
fn movement_round_cached(
    state: &mut GameState,
    round: u64,
    paths: &BTreeMap<UnitId, Vec<Hex>>,
    stopped: &mut BTreeSet<UnitId>,
    pursuit: &mut Pursuit,
    held: &mut Vec<battle::HeldShot>,
    standby: &BTreeMap<UnitId, CityId>,
    support: &mut CitySupport,
    occ: &mut Occupancy,
    borders: &mut MovementBorderCache,
    routing: &mut RoundRouting,
    rs: &mut RoundScratch,
    prev_seen: Option<&BTreeMap<TeamId, crate::bitset::BitSet>>,
    remember: bool,
    initial_public_dirty: bool,
    events: &mut Vec<Event>,
) -> Option<Option<BTreeMap<TeamId, crate::bitset::BitSet>>> {
    // Occupation lock: a locked unit never leaves its city; its route is dropped.
    if state.cities.values().any(|c| c.occupied_from.is_some()) {
        let locked: Vec<UnitId> = state
            .units
            .values()
            .filter(|u| u.goto.is_some() && super::occupation::lock(state, u).is_some())
            .map(|u| u.id)
            .collect();
        for id in locked {
            state.units.get_mut(&id).expect("unit").goto = None;
        }
    }
    for u in state.units.values_mut() {
        if u.goto == Some(u.pos) {
            u.goto = None;
        }
        if u.goto.is_none() {
            u.path.clear();
            u.path_stop_on_block = false;
            u.attack_target = None;
        }
    }
    super::occupation::make_way(state, stopped, events);
    // Drop the deferred report on entry, death or city loss, including after
    // the last round. A failed sortie can clear the order for next turn
    // without invalidating the step already declared this turn.
    support.waiting.retain(|id, (city, step, _)| {
        state
            .units
            .get(id)
            .is_some_and(|u| u.owner == step.owner && u.pos == step.from)
            && state
                .cities
                .get(city)
                .is_some_and(|c| c.owner == step.owner && c.pos == step.to)
    });
    // `state.units` iterates in ascending `UnitId` order, so `movers` is sorted.
    rs.movers.clear();
    rs.movers.extend(
        state
            .units
            .values()
            .filter(|u| {
                u.goto.is_some()
                    && !stopped.contains(&u.id)
                    && (u.moves_left > 0 || is_harrying_active(state, pursuit, u.id))
            })
            .map(|u| u.id),
    );
    if rs.movers.is_empty() {
        return None;
    }
    occ.rebuild(state);
    let at = |h: Hex| occ.at(h);
    attacking_in_place(state, occ, &rs.movers, &mut rs.staying, &mut rs.clearing);
    routing.reset(state, occ, &rs.movers, &rs.staying, &rs.clearing);

    // 1. Declare.
    rs.intents.clear();
    rs.clear_reservations();
    let mut has_attack_intent = false;
    for mi in 0..rs.movers.len() {
        let id = rs.movers[mi];
        let harrying = is_harrying_active(state, pursuit, id);
        let u = &state.units[&id];
        let goto = u.goto.expect("mover has a goto");
        let res_slot = rs.reserved_slot_index((u.owner, is_military(u.kind)));
        // Follow a fleeing Settler to the foot of the mountain. Only an
        // active pursuer that reached the last step was stopped by shelter.
        let sheltered = inaccessible_peak(state, u.owner, goto)
            && pursuit.chasing.get(&id).is_some_and(|&(target, _)| {
                u.attack_target == Some(target) && at(goto).civilian == Some(target)
            });
        if sheltered && u.pos.distance(goto) == 1 {
            pursuit.sheltered.insert(id, goto);
            stopped.insert(id);
            continue;
        }
        let attack_only = peak_attack(state, occ, u, goto);
        let route = if let Some(path) = paths.get(&id) {
            // Own traffic can wait for a round without moving. Advance the route cursor
            // by position, not round number, so waiting cannot skip an exploration step.
            let cursor = path.iter().position(|h| *h == u.pos).map_or(0, |i| i + 1);
            path.get(cursor)
                .copied()
                .filter(|h| u.pos.distance(*h) == 1 && state.unit_step_cost(u, *h).is_some())
                .filter(|h| {
                    // Planning validates remembered borders; resolution must also honor
                    // borders revealed along the route, without probing them in validate.
                    let open = |at| {
                        state
                            .map
                            .get(at)
                            .is_some_and(|t| state.passage_allowed(u.owner, u.kind, t.owner))
                    };
                    let exits = (!open(u.pos)).then(|| exits_from(state, u.owner));
                    path::border_step(&state.map, u.pos, *h, open, exits.as_deref())
                })
                .map(StepRoute::Single)
        } else {
            next_step(
                state,
                borders,
                routing,
                &rs.reservations[res_slot].1,
                id,
                goto,
                harrying,
                attack_only || sheltered,
            )
        };
        let u = &state.units[&id];
        let Some(mut to) = route.as_ref().and_then(StepRoute::first) else {
            let held = routing.held.contains(&id);
            let why = Event::MoveBlocked {
                unit: id,
                owner: u.owner,
                at: u.pos,
                toward: u.path.first().copied().unwrap_or(goto),
                reason: if held {
                    ENEMIES_IN_THE_WAY
                } else if u.path_stop_on_block {
                    "confirmed route is blocked"
                } else {
                    "no route to the destination"
                }
                .into(),
            };
            if pursuit.chasing.contains_key(&id) {
                pursuit.blocked.insert(id, why);
            } else {
                events.push(why);
            }
            let u = state.units.get_mut(&id).expect("unit");
            if u.path_stop_on_block || held {
                u.needs_orders = true;
            } else {
                u.goto = None;
                if attack_only || sheltered {
                    u.attack_target = None;
                }
            }
            stopped.insert(id);
            continue;
        };
        // A route that starts across friends that stay put hops over them in one move and
        // lands on the first tile beyond, paying every tile it crossed (Civ 6, user
        // 2026-10-21): a unit never ends a move on a friend. A hop it cannot pay for this
        // round waits for the next turn on the last free tile it passed; one that has no
        // landing (an enemy beyond, or the route ends on the friend) is the plain step
        // into the friend, which fails as it always did.
        let mut hop_cost = None;
        let max_moves = state.unit_moves_of(u);
        if to != goto
            && let Some(route) = route.as_ref().and_then(StepRoute::multi)
            && let Some(start_idx) = state.map.index(u.pos)
        {
            let flags = routing.flags_for(state, borders, u.owner, is_military(u.kind));
            if let Some((landing, total)) = path::hop(
                route,
                u.pos,
                |a, b| state.unit_edge_cost(u, a, b),
                |h| {
                    state.map.index(h).is_some_and(|i| {
                        (flags[i] & BIT_PASSABLE_CITY) != 0
                            || (i != start_idx && (flags[i] & BIT_PASSABLE_FRIEND) != 0)
                    })
                },
            ) {
                let o = at(landing);
                let foe = o
                    .city
                    .is_some_and(|c| hostile(state, u.owner, state.cities[&c].owner))
                    || [o.military, o.civilian].iter().flatten().any(|v| {
                        !state.same_team(u.owner, state.units[v].owner)
                            && !state.allied(u.owner, state.units[v].owner)
                    });
                if !foe && (total <= u.moves_left || (harrying && total <= max_moves)) {
                    to = landing;
                    hop_cost = Some(total);
                } else if !foe
                    && total
                        <= max_moves
                            + state.map.turn_start_bonus(
                                u.pos,
                                &state.setup.rule_experiments,
                                state.knows_railways(u.owner),
                            )
                {
                    stopped.insert(id);
                    continue;
                }
            }
        }
        if to == goto
            && let Some(city) = state.city_at(to).filter(|c| state.allied(c.owner, u.owner))
        {
            events.push(Event::MoveBlocked {
                unit: id,
                owner: u.owner,
                at: u.pos,
                toward: to,
                reason: format!(
                    "Allied units can pass through {} but can't stop there.",
                    city.name
                ),
            });
            let u = state.units.get_mut(&id).expect("unit");
            u.goto = None;
            u.path.clear();
            u.path_stop_on_block = false;
            u.needs_orders = true;
            stopped.insert(id);
            continue;
        }
        let attack_only = attack_only && to == goto;
        let cost = if attack_only {
            state
                .mountain_attack_cost(u, u.pos, to)
                .expect("attacking a peak")
        } else {
            hop_cost.unwrap_or_else(|| {
                state
                    .unit_edge_cost(u, u.pos, to)
                    .expect("path steps are passable")
            })
        };
        let normal_step = can_step(u.moves_left, max_moves, cost);
        if !normal_step && !harrying {
            stopped.insert(id);
            continue;
        }
        // Harrying extra steps must visit a new tile (unless striking the target at `goto`),
        // guaranteeing deterministic loop termination even in multi-unit pursuit cycles.
        if !normal_step
            && to != goto
            && pursuit
                .harrying_visited
                .get(&id)
                .is_some_and(|v| v.contains(&to))
        {
            stopped.insert(id);
            continue;
        }
        // 2. Classify against the snapshot.
        let o = at(to);
        let military = is_military(u.kind);
        let hostile_unit = |v: &UnitId| hostile(state, u.owner, state.units[v].owner);
        let hostile_city = |c: &CityId| hostile(state, u.owner, state.cities[c].owner);
        let peaceful_city = o.city.is_some_and(|c| {
            let owner = state.cities[&c].owner;
            !state.same_team(u.owner, owner)
                && !state.allied(owner, u.owner)
                && !hostile(state, u.owner, owner)
        });
        let neutral_unit = o.military.iter().chain(o.civilian.iter()).find(|v| {
            let owner = state.units[v].owner;
            !state.same_team(u.owner, owner)
                && !state.allied(u.owner, owner)
                && !hostile(state, u.owner, owner)
        });
        // Barbarians never attack, shoot or capture anything of the Celts (`barbarians::spares`).
        let spared = u.owner.is_barbarian()
            && (o
                .military
                .iter()
                .chain(o.civilian.iter())
                .any(|v| super::barbarians::spares(state, state.units[v].owner))
                || o.city
                    .is_some_and(|c| super::barbarians::spares(state, state.cities[&c].owner)));
        let closed = !state.unit_in_open_land(u);
        let attacks_from_closed = closed
            && (o.military.iter().any(hostile_unit)
                || o.civilian.iter().any(hostile_unit)
                || o.city.iter().any(hostile_city));
        let enemy_on_route = to != goto
            && (o.military.iter().any(hostile_unit)
                || o.civilian.iter().any(hostile_unit)
                || o.city.iter().any(hostile_city));
        if neutral_unit.is_some()
            || peaceful_city
            || attacks_from_closed
            || enemy_on_route
            || spared
        {
            let reason = if spared {
                "barbarians don't attack the Celts".into()
            } else if let Some(b) = neutral_unit {
                // Name who is there: a move never attacks a unit of a team at Peace.
                let b = &state.units[b];
                let p = state.player(b.owner);
                format!(
                    "{PEACE_BLOCK_PREFIX}{}'s {}",
                    p.name,
                    state.setup.rule_experiments.unit_name(p.faction, b.kind)
                )
            } else if peaceful_city {
                "at Peace: foreign city occupied".into()
            } else if attacks_from_closed {
                "cannot attack from closed foreign territory".into()
            } else {
                "enemy in the way".into()
            };
            events.push(Event::MoveBlocked {
                unit: id,
                owner: u.owner,
                at: u.pos,
                toward: to,
                reason,
            });
            stopped.insert(id);
            continue;
        }
        // A pursuit attacks the unit it was ordered to attack. A hostile civilian that moved
        // under a hostile escort is screened by it: the pursuer fights the escort under the
        // ordinary combat rules (rules 102), and takes the civilian only if it wins and moves in.
        // Under any other defender (a city, a military target's new stack) it stops beside it.
        if let Some(&(target, _)) = pursuit.chasing.get(&id)
            && to == goto
            && u.attack_target == Some(target)
        {
            // A city with HP shields its garrison, so the pursuer would only hit the city.
            let shielded = o.city.filter(hostile_city).is_some_and(|c| {
                combat::city_tile_defender(state.cities[&c].hp, true)
                    == combat::CityTileDefender::City
            });
            let escort_screens = o.civilian == Some(target)
                && o.military.as_ref().is_some_and(hostile_unit)
                && o.city.is_none();
            let hits_target = if o.military.is_some() {
                (o.military == Some(target) || escort_screens) && !shielded
            } else {
                o.civilian == Some(target) && !o.city.iter().any(hostile_city)
            };
            // A horse chases its target up to a city, never into it, whatever the city's HP (#4642).
            let at_city = pursuit.chases.contains_key(&id) && o.city.iter().any(hostile_city);
            if !hits_target || at_city {
                if at_city || o.civilian == Some(target) && o.city.iter().any(hostile_city) {
                    pursuit.sheltered.insert(id, goto);
                }
                stopped.insert(id);
                continue;
            }
            if escort_screens && o.military != Some(target) {
                pursuit
                    .screening
                    .insert(id, o.military.expect("escort screens"));
            }
        }
        let step = if !military {
            if o.military.iter().any(hostile_unit)
                || o.civilian.iter().any(hostile_unit)
                || o.city.iter().any(hostile_city)
            {
                events.push(Event::MoveBlocked {
                    unit: id,
                    owner: u.owner,
                    at: u.pos,
                    toward: to,
                    reason: "enemy in the way".into(),
                });
                stopped.insert(id);
                continue;
            }
            Step::Move
        } else if let Some(c) = o.city.filter(hostile_city) {
            // Civ 6: the city takes the attack while it has HP; its garrison only at 0 HP.
            let garrison = o.military.filter(hostile_unit);
            match (
                combat::city_tile_defender(state.cities[&c].hp, garrison.is_some()),
                garrison,
            ) {
                (combat::CityTileDefender::Garrison, Some(g)) => Step::Attack(Target::Unit(g)),
                _ => Step::Attack(Target::City(c)),
            }
        } else if let Some(v) = o.military.filter(hostile_unit) {
            Step::Attack(Target::Unit(v))
        } else {
            Step::Move
        };
        if matches!(step, Step::Attack(_)) {
            has_attack_intent = true;
        }
        rs.intents.insert(
            id,
            Intent {
                unit: id,
                owner: u.owner,
                military,
                from: u.pos,
                to,
                cost,
                step,
                attack_only,
            },
        );
        let target = at(goto);
        let attacks_from_next = to.distance(goto) == 1
            && (target
                .city
                .is_some_and(|c| hostile(state, u.owner, state.cities[&c].owner))
                || target
                    .military
                    .is_some_and(|v| hostile(state, u.owner, state.units[&v].owner))
                || !military
                    && target
                        .civilian
                        .is_some_and(|v| hostile(state, u.owner, state.units[&v].owner)));
        if let Some(to_idx) = state.map.index(to) {
            let slot = &mut rs.reservations[res_slot].1;
            if !slot.iter().any(|&(ti, _)| ti == to_idx) {
                slot.push((
                    to_idx,
                    to != goto && (u.moves_left > cost || harrying) && !attacks_from_next,
                ));
            }
        }
    }
    let intents = &mut rs.intents;
    // A barbarian never enters a tile a Celtic unit steps onto this round: that would be a
    // meeting the barbarians started, and they never fight the Celts.
    if intents.values().any(|i| i.owner.is_barbarian()) {
        let celtic_steps: BTreeSet<Hex> = intents
            .values()
            .filter(|i| super::barbarians::spares(state, i.owner))
            .map(|i| i.to)
            .collect();
        if !celtic_steps.is_empty() {
            let clashing: Vec<UnitId> = intents
                .values()
                .filter(|i| i.owner.is_barbarian() && celtic_steps.contains(&i.to))
                .map(|i| i.unit)
                .collect();
            for id in clashing {
                if let Some(i) = intents.remove(&id) {
                    events.push(Event::MoveBlocked {
                        unit: id,
                        owner: i.owner,
                        at: i.from,
                        toward: i.to,
                        reason: "barbarians don't attack the Celts".into(),
                    });
                    stopped.insert(id);
                }
            }
        }
    }
    // Swaps between hostile military units become one meeting.
    if has_attack_intent {
        let swaps: Vec<(UnitId, UnitId)> = intents
            .values()
            .filter_map(|i| match i.step {
                Step::Attack(Target::Unit(v)) => intents
                    .get(&v)
                    .filter(|j| j.step == Step::Attack(Target::Unit(i.unit)))
                    .map(|_| (i.unit, v)),
                _ => None,
            })
            .collect();
        for (a, b) in swaps {
            intents.get_mut(&a).expect("intent").step = Step::Meet(b);
        }
    }

    // A distant melee attack does not pin a horse that declares a move in the same round.
    // The order stays aimed at the horse's turn-start tile and ends after the horse rides away.
    if !pursuit.outrider.is_empty() {
        let escaping: Vec<UnitId> = intents
            .values()
            .filter_map(|i| match i.step {
                Step::Attack(Target::Unit(target))
                    if pursuit.outrider.contains(&i.unit)
                        && intents.get(&target).is_some_and(|j| j.step == Step::Move) =>
                {
                    Some(i.unit)
                }
                _ => None,
            })
            .collect();
        for id in escaping {
            intents.remove(&id);
            stopped.insert(id);
        }
    }

    // Reinforcement goes first (user, 2026-10-04): a unit stepping into its owner's own empty
    // city, which an enemy is attacking this round, arrives before that attack and is the
    // garrison it meets. The owner's other units stepping in are its relief (user,
    // 2026-11-11): they wait outside the contest for the tile, take over in order as each
    // garrison falls or steps out, and the city falls only when all of them are dead.
    // Waiting never declares a new move or reserves a route. Only an assault
    // brings the step back, including when a simultaneous hit cuts support.
    for (&id, (_, step, _)) in &support.waiting {
        if besieged(state, step, intents, held) {
            intents.insert(id, *step);
        }
    }
    // A unit bought this turn beside its garrisoned city stands by as if ordered to step in;
    // `reserves` keeps it only when an enemy attacks the city this round.
    let mut standing_by: BTreeSet<UnitId> = BTreeSet::new();
    for (&id, &city) in standby {
        let (Some(u), Some(c)) = (state.units.get(&id), state.cities.get(&city)) else {
            continue;
        };
        if intents.contains_key(&id) || c.owner != u.owner || u.pos.distance(c.pos) != 1 {
            continue;
        }
        standing_by.insert(id);
        intents.insert(
            id,
            Intent {
                unit: id,
                owner: u.owner,
                military: true,
                from: u.pos,
                to: c.pos,
                cost: 0,
                step: Step::Move,
                attack_only: false,
            },
        );
    }
    let mut relief: BTreeMap<Hex, Vec<Intent>> = BTreeMap::new();
    let reserve_queues = if has_attack_intent || !held.is_empty() {
        reserves(state, intents, occ, held)
    } else {
        BTreeMap::new()
    };
    for id in &standing_by {
        if !reserve_queues.values().flatten().any(|u| u == id) {
            intents.remove(id);
        }
    }
    for (tile, queue) in reserve_queues {
        let mut queue: Vec<Intent> = queue
            .into_iter()
            .map(|id| intents.remove(&id).expect("reserve has an intent"))
            .collect();
        if occ.at(tile).military.is_some() {
            relief.insert(tile, queue);
            continue;
        }
        let i = queue.remove(0);
        let id = i.unit;
        if !queue.is_empty() {
            relief.insert(tile, queue);
        }
        let city = occ.at(tile).city.expect("reinforced tile is a city");
        enter_own_city(state, i, city, events);
        if occ.at(i.from).military == Some(id) {
            occ.set_military(i.from, None);
        }
        occ.set_military(tile, Some(id));
        // The city's HP still absorbs first; at 0 HP the attack now fights the garrison.
        if combat::city_tile_defender(state.cities[&city].hp, true)
            == combat::CityTileDefender::Garrison
        {
            for j in intents.values_mut() {
                if j.to == tile && matches!(j.step, Step::Attack(Target::City(_))) {
                    j.step = Step::Attack(Target::Unit(id));
                }
            }
        }
    }
    let at = |h: Hex| occ.at(h);
    let cut = if has_attack_intent {
        cut_supporters(state, intents, occ)
    } else {
        BTreeSet::new()
    };

    // Capture pins: civilians a hostile military unit steps onto stay and are captured. An
    // attacked unit is never pinned: it takes the hit and completes its step (G21).
    let mut pinned: BTreeSet<UnitId> = BTreeSet::new();
    for i in intents.values() {
        match i.step {
            Step::Move if i.military => {
                if let Some(c) = at(i.to)
                    .civilian
                    .filter(|c| hostile(state, i.owner, state.units[c].owner))
                {
                    pinned.insert(c);
                }
            }
            _ => {}
        }
    }

    // 3. Engagements, all planned from the snapshot.
    let claimants = &mut rs.claimants;
    claimants.clear();
    claimants.extend(
        intents
            .values()
            .filter(|i| !i.attack_only)
            .map(|i| (i.to, i.military, i.unit)),
    );
    if claimants.len() > 1 {
        claimants.sort_by_key(|&(h, m, _)| (h, m));
    }
    let fights = &mut rs.fights;
    fights.clear();
    let mut pairs: BTreeSet<(UnitId, UnitId)> = BTreeSet::new();
    // An ungarrisoned zero-HP city cannot fight. A defender-side entrant meets the attackers;
    // attackers arbitrate capture after combat (by force between rival sides) instead of
    // attacking ruins.
    let mut contested_ruins: BTreeSet<Hex> = BTreeSet::new();
    {
        let mut gi = 0;
        while gi < claimants.len() {
            let (tile, military, _) = claimants[gi];
            let mut gend = gi + 1;
            while gend < claimants.len()
                && claimants[gend].0 == tile
                && claimants[gend].1 == military
            {
                gend += 1;
            }
            if military
                && at(tile).military.is_none()
                && at(tile).city.is_some_and(|c| state.cities[&c].hp == 0)
            {
                contested_ruins.insert(tile);
            }
            gi = gend;
        }
    }
    if has_attack_intent {
        for i in intents.values() {
            match i.step {
                Step::Attack(Target::City(_)) if contested_ruins.contains(&i.to) => {}
                Step::Attack(t) => fights.push(battle::plan_fight_on(
                    state,
                    i.unit,
                    t,
                    FightKind::Melee,
                    // Caught moving away: a parting hit (G21).
                    matches!(t, Target::Unit(v)
                        if intents.get(&v).is_some_and(|j| j.step == Step::Move)),
                )),
                Step::Meet(v) => {
                    let pair = (i.unit.min(v), i.unit.max(v));
                    if pairs.insert(pair) {
                        fights.push(battle::plan_fight(
                            state,
                            pair.0,
                            Target::Unit(pair.1),
                            FightKind::Meeting,
                        ));
                    }
                }
                Step::Move => {}
            }
        }
    }
    {
        let mut gi = 0;
        while gi < claimants.len() {
            let (tile, military, _) = claimants[gi];
            let mut gend = gi + 1;
            while gend < claimants.len()
                && claimants[gend].0 == tile
                && claimants[gend].1 == military
            {
                gend += 1;
            }
            let group = &claimants[gi..gend];
            gi = gend;
            // A lone hostile civilian does not defend its tile. The military claimants
            // must settle their meeting before the survivor can capture it.
            if !military
                || group.len() < 2
                || (at(tile).military.is_some() || at(tile).city.is_some())
                    && !contested_ruins.contains(&tile)
            {
                continue;
            }
            // Two rivals both assaulting the city do not fight each other: force decides.
            let city_owner = at(tile).city.map(|c| state.cities[&c].owner);
            for (k, &(_, _, a)) in group.iter().enumerate() {
                for &(_, _, b) in &group[k + 1..] {
                    let owners = (state.units[&a].owner, state.units[&b].owner);
                    if city_owner
                        .is_some_and(|c| hostile(state, owners.0, c) && hostile(state, owners.1, c))
                    {
                        continue;
                    }
                    if hostile(state, owners.0, owners.1)
                        && [a, b].iter().all(|id| {
                            let u = &state.units[id];
                            state.unit_in_open_land(u)
                        })
                        && pairs.insert((a.min(b), a.max(b)))
                    {
                        let mut fight = battle::plan_fight(
                            state,
                            a.min(b),
                            Target::Unit(a.max(b)),
                            FightKind::Meeting,
                        );
                        fight.at = tile;
                        fights.push(fight);
                    }
                }
            }
        }
    }
    // Held shots (Sam, 2026-11-21): once a defender stands on or steps into the fallen city
    // they were aimed at, they strike it now, after it slipped in and before this round's melee
    // (first in the stage, so supporters share them and the melee meets what is left).
    let mut fired = Vec::new();
    if !held.is_empty() {
        let mut volleys = Vec::new();
        held.retain(|h| {
            let Some(city) = state.cities.get(&h.city) else {
                return false;
            };
            let defender = at(city.pos).military.filter(|g| {
                state
                    .units
                    .get(g)
                    .is_some_and(|g| hostile(state, h.owner, g.owner))
            });
            match defender {
                Some(g) if state.units.contains_key(&h.attacker) => {
                    let mut shot =
                        battle::plan_fight(state, h.attacker, Target::Unit(g), FightKind::Ranged);
                    shot.at = city.pos;
                    volleys.push(shot);
                    fired.push(*h);
                    false
                }
                _ => state.units.contains_key(&h.attacker),
            }
        });
        if !volleys.is_empty() {
            volleys.append(fights);
            *fights = volleys;
        }
    }
    let attackers = &mut rs.attackers;
    attackers.clear();
    for f in fights.iter() {
        if let Target::Unit(d) = f.target {
            if !pursuit.chasing.is_empty() {
                for (pursuer, prey) in [(f.attacker, d), (d, f.attacker)] {
                    if pursuit.chasing.get(&pursuer).is_some_and(|c| c.0 == prey) {
                        pursuit.fought.insert(pursuer, f.at);
                    }
                }
            }
            if !pursuit.screening.is_empty() && pursuit.screening.get(&f.attacker) == Some(&d) {
                pursuit.fought_escort.insert(f.attacker);
            }
        }
        attackers.push(f.attacker);
        if let (FightKind::Meeting, Target::Unit(d)) = (f.kind, f.target) {
            attackers.push(d);
        }
    }
    if attackers.len() > 1 {
        attackers.sort_unstable();
        attackers.dedup();
    }
    let is_attacker = |id: UnitId| attackers.binary_search(&id).is_ok();

    // Rival assaults: each claimant's and shooter's force, from the snapshot.
    let mut forces: BTreeMap<Hex, BTreeMap<UnitId, i32>> = BTreeMap::new();
    {
        let mut gi = 0;
        while gi < claimants.len() {
            let (tile, military, _) = claimants[gi];
            let mut gend = gi + 1;
            while gend < claimants.len()
                && claimants[gend].0 == tile
                && claimants[gend].1 == military
            {
                gend += 1;
            }
            let group: Vec<_> = claimants[gi..gend]
                .iter()
                .filter(|(_, _, u)| !cut.contains(u))
                .copied()
                .collect();
            gi = gend;
            if !military || group.len() < 2 {
                continue;
            }
            let Some(c) = at(tile).city else { continue };
            let city_owner = state.cities[&c].owner;
            let owner = |u: &UnitId| state.units[u].owner;
            if !group
                .iter()
                .all(|&(_, _, u)| hostile(state, owner(&u), city_owner))
                || group.iter().all(|&(_, _, a)| {
                    group
                        .iter()
                        .all(|&(_, _, b)| state.same_team(owner(&a), owner(&b)))
                })
            {
                continue;
            }
            let mut force: BTreeMap<UnitId, i32> = group
                .iter()
                .map(|&(_, _, u)| (u, battle::city_force(state, u, c, false)))
                .collect();
            for h in held.iter().chain(&fired).filter(|h| h.city == c) {
                if hostile(state, h.owner, city_owner) && !force.contains_key(&h.attacker) {
                    force.insert(h.attacker, battle::city_force(state, h.attacker, c, true));
                }
            }
            for e in events.iter() {
                if let Event::Battle {
                    attacker: crate::events::Attacker::Unit(a),
                    attacker_owner,
                    at: hit,
                    ranged: true,
                    ..
                } = e
                    && *hit == tile
                    && state.units.contains_key(a)
                    && hostile(state, *attacker_owner, city_owner)
                    && !force.contains_key(a)
                {
                    force.insert(*a, battle::city_force(state, *a, c, true));
                }
            }
            forces.insert(tile, force);
        }
    }

    // 4. Damage, all at once. A garrison stepping out of its city is not reached by overflow.
    if !fights.is_empty() {
        let leaving: BTreeSet<UnitId> = intents
            .values()
            .filter(|i| i.step == Step::Move)
            .chain(relief.values().flatten())
            .map(|i| i.unit)
            .collect();
        // Supporters share what gets past the city's HP from where they stand (designer,
        // 2026-11-15); the healthiest one left enters as garrison afterwards if the garrison fell.
        let relief_cities: BTreeMap<CityId, Vec<UnitId>> = relief
            .iter()
            .map(|(tile, queue)| {
                (
                    occ.at(*tile).city.expect("relief steps into a city"),
                    queue.iter().map(|i| i.unit).collect(),
                )
            })
            .collect();
        let chain = battle::carried_damage(state, fights, &leaving, &relief_cities);
        battle::apply_movement_fights_mut(
            state,
            fights,
            &chain,
            &mut support.pooled_replies,
            events,
        );
    }
    let at = |h: Hex| occ.at(h);
    // One attack per order (G18, rules 121): every surviving unit that attacked (including
    // meeting participants and assaults on an ungarrisoned 0-HP city) ends its order after
    // movement completes and returns to the order queue, whether or not its target survived
    // or the attacker advanced.
    if !attackers.is_empty() || has_attack_intent {
        pursuit.engaged.extend(
            attackers
                .iter()
                .copied()
                .chain(
                    intents
                        .values()
                        .filter(|i| matches!(i.step, Step::Attack(_)))
                        .map(|i| i.unit),
                )
                .filter(|u| state.units.contains_key(u)),
        );
    }
    for &id in attackers.iter() {
        if let Some(u) = state.units.get_mut(&id) {
            u.moves_left = 0;
            u.fortify = 0;
            stopped.insert(id);
        }
    }

    // 5-6. Who advances.
    let alive = |s: &GameState, id: UnitId| s.units.contains_key(&id);
    let alive_claimants = |s: &GameState, to: Hex, military: bool| -> Vec<UnitId> {
        claimant_slice(claimants, to, military)
            .iter()
            .map(|&(_, _, u)| u)
            .filter(|&u| alive(s, u))
            .collect()
    };
    let mut reasons: BTreeMap<UnitId, String> = BTreeMap::new();
    // Units whose step waited on a friend's attack that did not clear its tile (issue 892): they
    // stay put and ask for orders, never improvising another way round.
    let behind_attack = &mut rs.behind_attack;
    behind_attack.clear();
    // Each supported city's new garrison: the supporter alive that can soak the most
    // (`battle::soak`, ties to the lowest id), unless the garrison stayed and lived; it enters once a surviving garrison steps
    // out. Supporters rejoin the advance pass, but never as claimants: they neither block nor
    // are blocked by the enemy's claim.
    let mut holders: BTreeMap<Hex, (UnitId, Option<UnitId>)> = BTreeMap::new();
    for (tile, queue) in &relief {
        let garrison = at(*tile).military.filter(|g| alive(state, *g));
        if garrison.is_some_and(|g| !may_leave(state, intents, g)) {
            continue;
        }
        // Asked of the steps, not the fights: a meeting names its attacker by unit id.
        let assault: Vec<UnitId> = intents
            .values()
            .filter(|j| {
                j.to == *tile
                    && hostile(state, j.owner, queue[0].owner)
                    && matches!(j.step, Step::Attack(_) | Step::Meet(_))
            })
            .map(|j| j.unit)
            .collect();
        let terrain = state.map.get(*tile).map_or(Terrain::Plains, |t| t.terrain);
        let strongest = queue
            .iter()
            .filter(|i| alive(state, i.unit))
            .max_by_key(|i| {
                (
                    battle::soak(state, i.unit, &assault, terrain),
                    std::cmp::Reverse(i.unit),
                )
            });
        if let Some(n) = strongest {
            holders.insert(*tile, (n.unit, garrison));
        }
    }
    let relief_units: BTreeSet<UnitId> = relief.values().flatten().map(|i| i.unit).collect();
    for i in relief.values().flatten() {
        if alive(state, i.unit) {
            intents.insert(i.unit, *i);
        }
    }
    // All teammates contesting a defeated enemy city select one captor. Sort by
    // approach tile so neither allocation order nor player seat can break an HP tie.
    let mut team_captors = BTreeMap::new();
    let mut decided: BTreeMap<UnitId, String> = BTreeMap::new();
    {
        let mut gi = 0;
        while gi < claimants.len() {
            let (tile, military, _) = claimants[gi];
            let mut gend = gi + 1;
            while gend < claimants.len()
                && claimants[gend].0 == tile
                && claimants[gend].1 == military
            {
                gend += 1;
            }
            let group = &claimants[gi..gend];
            gi = gend;
            if !military || holders.contains_key(&tile) {
                continue;
            }
            let Some(c) = at(tile).city else { continue };
            if state.cities[&c].hp != 0 {
                continue;
            }
            let mut rivals: Vec<UnitId> = group
                .iter()
                .map(|&(_, _, u)| u)
                .filter(|&u| alive(state, u) && !cut.contains(&u))
                .collect();
            if rivals.is_empty()
                || !hostile(state, state.units[&rivals[0]].owner, state.cities[&c].owner)
            {
                continue;
            }
            // A garrison that stands its ground keeps the city: nobody takes it this round.
            let held_by_garrison = at(tile)
                .military
                .is_some_and(|g| alive(state, g) && !may_leave(state, intents, g));
            if rivals
                .iter()
                .any(|r| !state.same_team(state.units[&rivals[0]].owner, state.units[r].owner))
            {
                // Rival teams, at war with each other or not: the one with the most force walks in
                // (user, 2026-11-11, Lucerne; 2026-11-14, Tara).
                // A claimant on the city owner's side keeps the old contest.
                let Some(force) = forces.get(&tile) else {
                    continue;
                };
                let (winners, reasons) = settle_by_force(state, tile, force, &rivals, &pinned);
                if !held_by_garrison {
                    decided.extend(reasons);
                }
                if winners.is_empty() {
                    continue;
                }
                rivals = winners;
            }
            // If this very stage broke the city and killed its garrison, the strongest
            // surviving melee participant in the combined assault takes it.
            if at(tile)
                .military
                .is_some_and(|g| !state.units.contains_key(&g))
            {
                let chosen = fights
                    .iter()
                    .filter(|f| {
                        f.kind == FightKind::Melee
                            && f.at == tile
                            && matches!(f.target, Target::City(_))
                            && state.units.contains_key(&f.attacker)
                            && !pinned.contains(&f.attacker)
                            && rivals.contains(&f.attacker)
                            && data::attacks_in_melee(state.units[&f.attacker].kind)
                    })
                    .max_by_key(|f| (f.attacker_strength.total, std::cmp::Reverse(f.attacker)))
                    .map(|f| f.attacker);
                if let Some(chosen) = chosen {
                    team_captors.insert(tile, chosen);
                    continue;
                }
            }
            // Otherwise the healthiest eligible unit takes it; among equally healthy units the
            // strongest (meeting strength, promotions included), then the lowest unit id (rules 103;
            // before, a seeded draw).
            let chosen = rivals
                .into_iter()
                .filter(|r| !pinned.contains(r) && data::attacks_in_melee(state.units[r].kind))
                .max_by_key(|r| {
                    let u = &state.units[r];
                    (u.hp, contest_strength(state, u), std::cmp::Reverse(*r))
                });
            if let Some(chosen) = chosen {
                team_captors.insert(tile, chosen);
            }
        }
    }
    // A cut-off supporter never keeps the captor out.
    for u in cut.iter().filter(|u| alive(state, **u)) {
        let to = intents[u].to;
        let garrison_stays = at(to)
            .military
            .is_some_and(|g| alive(state, g) && !may_leave(state, intents, g));
        if team_captors.contains_key(&to) {
            // Never a "blocked by" reason: the report reads that as a quiet turn beside the city.
            let why = if garrison_stays {
                CONTESTED
            } else {
                SUPPORT_CUT
            };
            decided.insert(*u, why.into());
        }
    }
    // Units of teams not at war contesting one tile: the strongest side moves in, the others
    // stay put; nobody attacks (Sam, 2026-11-22).
    let mut peaceful: BTreeMap<Hex, Vec<UnitId>> = BTreeMap::new();
    {
        let mut gi = 0;
        while gi < claimants.len() {
            let (tile, military, _) = claimants[gi];
            let mut gend = gi + 1;
            while gend < claimants.len()
                && claimants[gend].0 == tile
                && claimants[gend].1 == military
            {
                gend += 1;
            }
            let group = &claimants[gi..gend];
            gi = gend;
            if at(tile).city.is_some()
                || holders.contains_key(&tile)
                || (group.len() < 2 && !has_claimant_group(claimants, tile, !military))
            {
                continue;
            }
            peaceful.entry(tile).or_default().extend(
                group
                    .iter()
                    .map(|&(_, _, u)| u)
                    .filter(|u| alive(state, *u) && !decided.contains_key(u)),
            );
        }
    }
    let mut outmatched: BTreeSet<UnitId> = BTreeSet::new();
    for (tile, units) in &peaceful {
        if units.len() < 2 {
            continue;
        }
        let lost = settle_peaceful_contest(state, *tile, units, &pinned);
        outmatched.extend(lost.keys().copied());
        decided.extend(lost);
    }
    let waiting = &mut rs.waiting;
    waiting.clear();
    let succeeded = &mut rs.succeeded;
    succeeded.clear();
    let mut captures_city: BTreeMap<UnitId, CityId> = BTreeMap::new();
    let mut loots: BTreeMap<UnitId, CityId> = BTreeMap::new();
    let has_civilian_intents = intents
        .values()
        .any(|i| !i.military && alive(state, i.unit));
    let ok = &mut rs.ok;
    let failed_buf = &mut rs.failed_buf;
    for military in [true, false] {
        if !military && !has_civilian_intents {
            continue;
        }
        // Whether another team's military unit ends on `to`; known once the military pass is done.
        let blocked = |to: Hex, owner: PlayerId| {
            state.units.values().any(|u| {
                is_military(u.kind)
                    && to
                        == if succeeded.binary_search(&u.id).is_ok() {
                            intents[&u.id].to
                        } else {
                            u.pos
                        }
                    && !state.same_team(owner, u.owner)
            })
        };
        // Candidate -> the friendly unit it depends on leaving its target.
        ok.clear();
        for i in intents.values().filter(|i| i.military == military) {
            if i.attack_only || !alive(state, i.unit) {
                continue;
            }
            if !pinned.is_empty() && pinned.contains(&i.unit) {
                reasons.insert(i.unit, "pinned by an enemy attack".into());
                continue;
            }
            if let Some(r) = decided.get(&i.unit) {
                reasons.insert(i.unit, r.clone());
                continue;
            }
            // Different classes may stack only within a permanent team. Neutral claimants
            // left after `settle_peaceful_contest` (a tile with a city, or a war among the
            // claimants) bounce even when the other claimant is a civilian; neither enters
            // combat.
            let is_neutral_other = |ju: UnitId| {
                alive(state, ju)
                    && !decided.contains_key(&ju)
                    && intents.get(&ju).is_some_and(|j| {
                        !state.same_team(i.owner, j.owner) && !hostile(state, i.owner, j.owner)
                    })
            };
            let neutral_rival = claimant_slice(claimants, i.to, true)
                .iter()
                .any(|&(_, _, ju)| is_neutral_other(ju))
                || claimant_slice(claimants, i.to, false)
                    .iter()
                    .any(|&(_, _, ju)| is_neutral_other(ju))
                || (!relief.is_empty()
                    && relief
                        .get(&i.to)
                        .is_some_and(|g| g.iter().any(|r| is_neutral_other(r.unit))));
            if neutral_rival {
                reasons.insert(i.unit, "bounced: peaceful teams contested the tile".into());
                continue;
            }
            if at(i.to)
                .city
                .is_some_and(|c| hostile(state, i.owner, state.cities[&c].owner))
                && !data::attacks_in_melee(state.units[&i.unit].kind)
            {
                reasons.insert(i.unit, RANGED_CAPTURE.into());
                continue;
            }
            if military && let Some(&(holder, dep)) = holders.get(&i.to) {
                if i.unit == holder {
                    ok.insert(i.unit, dep);
                    continue;
                }
                if relief_units.contains(&i.unit) {
                    reasons.insert(i.unit, CITY_HELD.into());
                    continue;
                }
                if at(i.to)
                    .city
                    .is_some_and(|c| hostile(state, i.owner, state.cities[&c].owner))
                {
                    reasons.insert(i.unit, CITY_REINFORCED.into());
                    continue;
                }
                // Anyone else on the owner's side stays out too: the holder has the tile.
                let why = if cut.contains(&i.unit) {
                    SUPPORT_CUT
                } else {
                    "tile occupied"
                };
                reasons.insert(i.unit, why.into());
                continue;
            } else if !relief_units.is_empty() && relief_units.contains(&i.unit) {
                reasons.insert(i.unit, CITY_HELD.into());
                continue;
            }
            let group = claimant_slice(claimants, i.to, military);
            if group.len() > 1 {
                let mut rivals = alive_claimants(state, i.to, military);
                if !outmatched.is_empty() {
                    rivals.retain(|r| !outmatched.contains(r));
                }
                if rivals.len() > 1 {
                    if team_captors.contains_key(&i.to) {
                        // Wait until dependencies resolve before choosing the city captor.
                    } else if rivals.iter().all(|r| state.units[r].owner == i.owner) {
                        if same_owner_entrant(state, i.to, military, &rivals, &pinned)
                            != Some(i.unit)
                        {
                            waiting.push(i.unit);
                            reasons.insert(i.unit, "waiting for another of your units".into());
                            continue;
                        }
                    } else {
                        let friendly = rivals
                            .iter()
                            .all(|r| !hostile(state, i.owner, state.units[r].owner));
                        reasons.insert(
                            i.unit,
                            if friendly {
                                "bounced: friendly units contested the tile"
                            } else {
                                CONTESTED
                            }
                            .into(),
                        );
                        continue;
                    }
                }
            }
            let o = at(i.to);
            let holder = if military { o.military } else { o.civilian };
            let mut dep = None;
            if let Some(h) = holder.filter(|h| alive(state, *h)) {
                let departing_zero_hp_garrison = military
                    && o.city.is_some_and(|c| {
                        state.cities[&c].hp == 0 && hostile(state, i.owner, state.cities[&c].owner)
                    })
                    && data::attacks_in_melee(state.units[&i.unit].kind)
                    && may_leave(state, intents, h);
                // A melee winner takes the tile (2026-12-04): an enemy stepping away from
                // the attack, having survived its parting hit (G21), is a dependency like a
                // departing friend. If its step succeeds, the attacker moves into the
                // vacated tile; if the step is blocked, it still holds the tile.
                let departing_enemy = military
                    && i.step == Step::Attack(Target::Unit(h))
                    && intents.get(&h).is_some_and(|j| j.step == Step::Move);
                if hostile(state, i.owner, state.units[&h].owner)
                    && !departing_zero_hp_garrison
                    && !departing_enemy
                {
                    continue;
                }
                dep = Some(h);
            }
            if let Some(c) = o
                .city
                .filter(|c| hostile(state, i.owner, state.cities[c].owner))
            {
                if military
                    && data::attacks_in_melee(state.units[&i.unit].kind)
                    && state.cities[&c].hp == 0
                {
                    // Barbarians never keep a city: they burn it, or loot a capital from
                    // outside its gates (`rules::barbarians::burns`).
                    if i.owner.is_barbarian() && !super::barbarians::burns(&state.cities[&c]) {
                        loots.insert(i.unit, c);
                        reasons.insert(i.unit, "looted the city".into());
                        continue;
                    }
                    captures_city.insert(i.unit, c);
                } else {
                    continue;
                }
            }
            if !military && blocked(i.to, i.owner) {
                reasons.insert(i.unit, "enemy in the way".into());
                continue;
            }
            ok.insert(i.unit, dep);
        }
        // Failures propagate along dependency links; cycles of candidates all succeed.
        loop {
            failed_buf.clear();
            for (&u, &dep) in ok.iter() {
                if dep.is_some_and(|d| !ok.contains_key(&d)) {
                    failed_buf.push(u);
                }
            }
            if failed_buf.is_empty() {
                break;
            }
            for &u in failed_buf.iter() {
                let dep = ok.remove(&u).flatten().expect("failed on a dependency");
                let atk = is_attacker(dep);
                if atk {
                    behind_attack.push(u);
                }
                reasons.insert(u, stayed_reason(state, dep, atk));
            }
        }
        if military && !team_captors.is_empty() {
            // Select only among claimants whose path to the city actually clears.
            // If the preferred captor's dependency failed, another eligible teammate
            // takes the city in this same round.
            for (tile, preferred) in &team_captors {
                let mut eligible: Vec<_> = ok
                    .keys()
                    .copied()
                    .filter(|u| intents[u].to == *tile)
                    .collect();
                if eligible.is_empty() {
                    // The garrison could not step out after all, so the city never fell.
                    if at(*tile)
                        .military
                        .is_some_and(|g| alive(state, g) && !ok.contains_key(&g))
                    {
                        for u in cut.iter().filter(|u| {
                            alive(state, **u) && intents.get(u).is_some_and(|i| i.to == *tile)
                        }) {
                            reasons.insert(*u, CONTESTED.into());
                        }
                    }
                    continue;
                }
                eligible.sort_by_key(|u| (std::cmp::Reverse(state.units[u].hp), intents[u].from));
                let chosen = if ok.contains_key(preferred) {
                    *preferred
                } else {
                    eligible[0]
                };
                for u in eligible.into_iter().filter(|u| *u != chosen) {
                    ok.remove(&u);
                    captures_city.remove(&u);
                    reasons.insert(u, "another teammate is capturing the city".into());
                }
            }
            // A follower of a claimant removed above must also stay behind.
            loop {
                failed_buf.clear();
                for (&u, &dep) in ok.iter() {
                    if dep.is_some_and(|d| !ok.contains_key(&d)) {
                        failed_buf.push(u);
                    }
                }
                if failed_buf.is_empty() {
                    break;
                }
                for &u in failed_buf.iter() {
                    let dep = ok.remove(&u).flatten().expect("failed on a dependency");
                    captures_city.remove(&u);
                    let atk = is_attacker(dep);
                    if atk {
                        behind_attack.push(u);
                    }
                    reasons.insert(u, stayed_reason(state, dep, atk));
                }
            }
        }
        succeeded.extend(ok.keys().copied());
    }
    if has_civilian_intents && succeeded.len() > 1 {
        succeeded.sort_unstable();
    }
    let has_succeeded = |id: UnitId| succeeded.binary_search(&id).is_ok();
    if !captures_city.is_empty() {
        captures_city.retain(|c, _| has_succeeded(*c));
    }
    // A garrison that could not leave after all was not relieved.
    for (tile, (holder, garrison)) in &holders {
        if garrison.is_some() && !has_succeeded(*holder) {
            reasons.retain(|u, r| r != CITY_REINFORCED || intents[u].to != *tile);
        }
    }

    // 7. Apply: moves, captures, ruins, stops.
    let mut any_mil_succeeded = false;
    for &id in succeeded.iter() {
        let i = intents[&id];
        any_mil_succeeded |= i.military;
        if !pursuit.harrying.is_empty() && pursuit.harrying.contains(&id) {
            pursuit.harrying_visited.entry(id).or_default().insert(i.to);
        }
        crate::diplomacy::follow_withdrawal(state, id, i.to);
        let u = state.units.get_mut(&id).expect("advancing unit is alive");
        u.pos = i.to;
        if let Some(k) = u.path.iter().position(|h| *h == i.to) {
            // A hop across friends lands several tiles along the confirmed route.
            u.path.drain(..=k);
        } else {
            u.path.clear();
            u.path_stop_on_block = false;
        }
        u.moves_left = if is_attacker(id) {
            0
        } else {
            (u.moves_left - i.cost).max(0)
        };
        u.fortify = 0;
        u.acted = true;
        if u.goto == Some(i.to) {
            u.goto = None;
        }
        events.push(Event::UnitMoved {
            unit: id,
            owner: i.owner,
            from: i.from,
            to: i.to,
        });
        if !relief_units.is_empty()
            && relief_units.contains(&id)
            && let Some(city) = at(i.to).city
        {
            events.push(Event::CityReinforced {
                unit: id,
                owner: i.owner,
                unit_kind: u.kind,
                city,
                at: i.to,
            });
        }
    }
    for (unit, city) in &captures_city {
        // An earlier capture this step can destroy this unit.
        let Some(owner) = state.units.get(unit).map(|u| u.owner) else {
            continue;
        };
        // An earlier capture this step may already have taken the city: only a hostile city is
        // taken.
        if !state
            .cities
            .get(city)
            .is_some_and(|c| hostile(state, owner, c.owner))
        {
            continue;
        }
        if owner.is_barbarian() {
            super::barbarians::burn_city(state, *city, *unit, events);
        } else {
            battle::capture_city(state, *city, owner, events);
        }
    }
    // A barbarian at a fallen capital's gates loots it (one loot per city and turn).
    if !loots.is_empty() {
        let mut looted = BTreeSet::new();
        for (unit, city) in &loots {
            if state.units.contains_key(unit)
                && state.cities.get(city).is_some_and(|c| {
                    c.hp == 0 && !state.units_at(c.pos).any(|u| is_military(u.kind))
                })
                && looted.insert(*city)
            {
                super::barbarians::loot_city(state, *city, *unit, events);
            }
        }
    }
    // Hostile civilians left under an arriving military unit are captured.
    if any_mil_succeeded {
        let civilians = &mut rs.civilians;
        civilians.clear();
        for c in state.units.values() {
            if !is_military(c.kind) {
                civilians.push((c.pos, c.id));
            }
        }
        if !civilians.is_empty() {
            for &id in succeeded.iter() {
                let i = intents[&id];
                if !i.military || !state.units.contains_key(&id) {
                    continue;
                }
                let captives: Vec<UnitId> = civilians
                    .iter()
                    .filter(|&&(pos, _)| pos == i.to)
                    .map(|&(_, c)| c)
                    .filter(|c| {
                        state
                            .units
                            .get(c)
                            .is_some_and(|cu| hostile(state, i.owner, cu.owner))
                    })
                    .collect();
                if !captives.is_empty() {
                    state.units.get_mut(&id).expect("captor").moves_left = 0;
                    stopped.insert(id);
                }
                for c in captives {
                    let cu = state.units.get_mut(&c).expect("captive");
                    let from = cu.owner;
                    cu.owner = i.owner;
                    cu.moves_left = 0;
                    cu.goto = None;
                    cu.path.clear();
                    cu.path_stop_on_block = false;
                    cu.standing_order = None;
                    cu.fortify = 0;
                    stopped.insert(c);
                    events.push(Event::SettlerCaptured {
                        unit: c,
                        from,
                        to: i.owner,
                        at: i.to,
                    });
                }
            }
        }
    }
    let events_before_ruins = events.len();
    for &id in succeeded.iter() {
        if state.units.contains_key(&id) {
            explore_ruin(state, id, events);
        }
    }
    let map_changed = !captures_city.is_empty() || events.len() != events_before_ruins;
    if map_changed {
        borders.clear();
    }
    let mut bounces: BTreeMap<Hex, Vec<UnitId>> = BTreeMap::new();
    for i in intents.values() {
        if has_succeeded(i.unit) {
            continue;
        }
        if !waiting.is_empty()
            && waiting.contains(&i.unit)
            && succeeded.iter().any(|id| intents[id].owner == i.owner)
            && !is_attacker(i.unit)
        {
            continue;
        }
        stopped.insert(i.unit);
        // A standby unit had no move of its own: staying beside its city is not a blocked move.
        if !standing_by.is_empty() && standing_by.contains(&i.unit) {
            continue;
        }
        if !state.units.contains_key(&i.unit)
            || (is_attacker(i.unit)
                && !reasons
                    .get(&i.unit)
                    .is_some_and(|r| reported_after_a_fight(r)))
        {
            continue;
        }
        // Check the actual garrison after swaps and other friendly traffic.
        let previous = support.waiting.remove(&i.unit);
        let waiting_city = at(i.to).city.filter(|city| {
            i.military
                && i.step == Step::Move
                && i.from.distance(i.to) == 1
                && (previous.is_some() || state.units[&i.unit].goto == Some(i.to))
                && state.cities.get(city).is_some_and(|c| c.owner == i.owner)
                && state
                    .units_at(i.to)
                    .any(|g| g.owner == i.owner && is_military(g.kind))
        });
        let u = state.units.get_mut(&i.unit).expect("blocked unit is alive");
        if u.path_stop_on_block {
            u.needs_orders = true;
        }
        if !behind_attack.is_empty() && behind_attack.contains(&i.unit) {
            u.goto = None;
            u.path.clear();
            u.path_stop_on_block = false;
            u.attack_target = None;
            u.needs_orders = true;
        }
        // A failed backfill or a cut in a later wave cannot undo support
        // already given. Only a quiet turn counts toward stopping the order.
        if waiting_city.is_some()
            && (relief_units.contains(&i.unit)
                || previous.is_some_and(|(_, _, reason)| reason == CITY_HELD))
        {
            reasons.insert(i.unit, CITY_HELD.into());
        }
        match reasons.get(&i.unit) {
            Some(r) if r.starts_with("bounced") => bounces.entry(i.to).or_default().push(i.unit),
            r => {
                let reason = r.cloned().unwrap_or_else(|| "tile occupied".into());
                if let Some(city) = waiting_city {
                    support.waiting.insert(i.unit, (city, *i, reason));
                } else {
                    events.push(i.blocked(reason));
                }
            }
        }
    }
    for (tile, units) in bounces {
        events.push(Event::Bounce { units, tile });
    }
    let need_seen = super::units::has_sleeping_units(state);
    if !remember {
        return Some(need_seen.then(|| visibility::seen_by_team(state)));
    }
    let public_map_dirty = (round == 0 && initial_public_dirty) || map_changed;
    let seen =
        visibility::update_explored_and_seen_incremental(state, true, public_map_dirty, prev_seen);
    Some(seen)
}

/// The shared test game uses Swiss seats. These fixtures need impassable ridges.
#[cfg(test)]
fn game_with_mountain_walls(teams: &[u8]) -> GameState {
    let mut s = super::test_support::game(teams);
    s.setup
        .rule_experiments
        .faction_rules_off
        .insert(crate::experiments::FactionRule::SwissAlpinePasses);
    s
}

#[cfg(test)]
mod tests {
    use super::super::test_support::*;
    use super::*;
    use crate::combat;
    use crate::orders::Order;
    use crate::types::Terrain;

    fn pos(s: &GameState, u: UnitId) -> Hex {
        s.units[&u].pos
    }

    fn battles(events: &[Event]) -> Vec<Event> {
        events
            .iter()
            .filter(|e| matches!(e, Event::Battle { .. }))
            .cloned()
            .collect()
    }

    /// Battles a unit started (city strike shots excluded).
    fn unit_battles(events: &[Event]) -> Vec<Event> {
        battles(events)
            .into_iter()
            .filter(|e| {
                matches!(
                    e,
                    Event::Battle {
                        attacker: crate::events::Attacker::Unit(_),
                        ..
                    }
                )
            })
            .collect()
    }

    #[test]
    fn always_one_step_rule() {
        assert!(can_step(2, 2, 2));
        assert!(can_step(2, 2, 5), "full moves: any single step");
        assert!(!can_step(1, 2, 2));
        assert!(can_step(1, 3, 1));
        assert!(!can_step(0, 2, 1));
    }

    #[test]
    fn outrider_allows_a_distant_spear_to_hit_a_stationary_horse() {
        let mut s = game(&[0, 1]);
        let spear = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let horse = unit(&mut s, 1, UnitKind::Horseman, hex(5, 4));
        let order = Order::MoveUnit {
            unit: spear,
            to: hex(5, 4),
        };
        let errors = crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&order));
        assert!(errors.is_empty());
        let (_, events) = resolve_units(&s, &orders(0, vec![order]));
        assert!(!unit_battles(&events).is_empty());

        s.units.get_mut(&spear).unwrap().pos = hex(4, 4);
        let adjacent = Order::MoveUnit {
            unit: spear,
            to: hex(5, 4),
        };
        assert!(
            crate::validate_orders(&s, PlayerId(0), std::slice::from_ref(&adjacent)).is_empty()
        );
        let (_, events) = resolve_units(&s, &orders(0, vec![adjacent]));
        assert!(!unit_battles(&events).is_empty());

        s.units.get_mut(&spear).unwrap().pos = hex(3, 4);
        s.units.get_mut(&horse).unwrap().kind = UnitKind::Tank;
        assert!(
            crate::validate_orders(
                &s,
                PlayerId(0),
                &[Order::MoveUnit {
                    unit: spear,
                    to: hex(5, 4)
                }]
            )
            .is_empty()
        );
    }

    #[test]
    fn mongols_route_around_a_foreign_spearman() {
        let mut s = game(&[0, 1]);
        s.players[0].faction = Faction::Mongols;
        let courier = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let guard = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, courier, hex(6, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, guard), hex(4, 4));
        assert_ne!(pos(&next, courier), hex(4, 4));
        assert_ne!(pos(&next, courier), hex(3, 4));
        assert!(unit_battles(&events).is_empty());
    }

    #[test]
    fn movement_costs_follow_terrain() {
        let mut s = game_with_mountain_walls(&[0, 1]);
        // Spearman (2 moves): grass (1) then forest (2) is not affordable with 1 left.
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(2, 2));
        set_terrain(&mut s, hex(4, 2), Terrain::Forest);
        goto(&mut s, u, hex(5, 2));
        // Force the route through the forest by walling the rows around it.
        for c in 2..7 {
            for r in [1, 3] {
                set_terrain(&mut s, hex(c, r), Terrain::Mountains);
            }
        }
        let (s1, _) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&s1, u), hex(3, 2));
        assert_eq!(s1.units[&u].moves_left, 1);
        let (s2, _) = resolve_units(&s1, &no_orders());
        assert_eq!(pos(&s2, u), hex(4, 2), "forest costs all 2 moves");
        assert_eq!(s2.units[&u].moves_left, 0);
        let (s3, _) = resolve_units(&s2, &no_orders());
        assert_eq!(pos(&s3, u), hex(5, 2));
        assert_eq!(s3.units[&u].goto, None, "arrived: goto cleared");
    }

    #[test]
    fn multi_turn_goto() {
        let mut s = game(&[0, 1]);
        let u = unit(&mut s, 0, UnitKind::Spearman, hex(1, 4));
        let mut st = resolve_units(
            &s,
            &orders(
                0,
                vec![Order::MoveUnit {
                    unit: u,
                    to: hex(6, 4),
                }],
            ),
        )
        .0;
        assert_eq!(st.units[&u].pos.distance(hex(1, 4)), 2);
        st = resolve_units(&st, &no_orders()).0;
        assert_eq!(st.units[&u].pos.distance(hex(1, 4)), 4);
        st = resolve_units(&st, &no_orders()).0;
        assert_eq!(pos(&st, u), hex(6, 4));
        assert_eq!(st.units[&u].goto, None);
        s = st;
        let explored = s.player(PlayerId(0)).explored.count();
        assert!(explored > 0, "tiles are revealed while moving");
    }

    #[test]
    fn friendly_units_contesting_a_tile_bounce() {
        let mut s = game(&[0, 0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(4, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, a), hex(3, 4));
        assert_eq!(pos(&next, b), hex(5, 4));
        assert_eq!(next.units[&a].goto, Some(hex(4, 4)), "goto kept");
        assert!(events.contains(&Event::Bounce {
            units: vec![a, b],
            tile: hex(4, 4)
        }));
        assert!(battles(&events).is_empty(), "teammates never fight");
    }

    #[test]
    fn military_and_civilian_share_a_tile() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 0, UnitKind::Settler, hex(5, 4));
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(4, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, a), hex(4, 4));
        assert_eq!(pos(&next, b), hex(4, 4));
    }

    #[test]
    fn friendly_chain_moves_together_and_blocked_link_blocks_it() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 4));
        let b = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        goto(&mut s, a, hex(3, 4));
        goto(&mut s, b, hex(4, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, a), hex(3, 4));
        assert_eq!(pos(&next, b), hex(4, 4));

        // A parked unit at the head blocks the whole chain.
        let c = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, a), hex(2, 4));
        assert_eq!(pos(&next, b), hex(3, 4));
        assert_eq!(pos(&next, c), hex(4, 4));
        let blocked = events
            .iter()
            .filter(|e| matches!(e, Event::MoveBlocked { .. }))
            .count();
        assert_eq!(blocked, 2);
    }

    #[test]
    fn friendly_cycles_rotate() {
        let mut s = game(&[0, 1]);
        // Three mutually adjacent hexes.
        let h0 = hex(4, 4);
        let h1 = h0.neighbor(0);
        let h2 = h0.neighbor(1);
        let a = unit(&mut s, 0, UnitKind::Spearman, h0);
        let b = unit(&mut s, 0, UnitKind::Spearman, h1);
        let c = unit(&mut s, 0, UnitKind::Spearman, h2);
        goto(&mut s, a, h1);
        goto(&mut s, b, h2);
        goto(&mut s, c, h0);
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!((pos(&next, a), pos(&next, b), pos(&next, c)), (h1, h2, h0));

        // A friendly swap is a two-cycle.
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, h0);
        let b = unit(&mut s, 0, UnitKind::Spearman, h1);
        goto(&mut s, a, h1);
        goto(&mut s, b, h0);
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!((pos(&next, a), pos(&next, b)), (h1, h0));
    }

    #[test]
    fn hostile_units_meeting_on_an_empty_tile_fight_without_bonuses() {
        let mut s = game(&[0, 1]);
        set_terrain(&mut s, hex(4, 4), Terrain::Hills);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        s.units.get_mut(&b).unwrap().fortify = 6;
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(4, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        let bs = battles(&events);
        assert_eq!(bs.len(), 1);
        let Event::Battle {
            meeting,
            attacker_strength,
            defender_strength,
            damage_to_attacker,
            damage_to_defender,
            attacker_roll,
            defender_roll,
            ..
        } = &bs[0]
        else {
            unreachable!()
        };
        assert!(*meeting);
        assert_eq!((attacker_strength.total, defender_strength.total), (20, 20));
        assert_eq!(*damage_to_defender, combat::damage(20, 20, *attacker_roll));
        assert_eq!(*damage_to_attacker, combat::damage(20, 20, *defender_roll));
        // Both survive: nobody advances; fought units lose fortification.
        assert_eq!(pos(&next, a), hex(3, 4));
        assert_eq!(pos(&next, b), hex(5, 4));
        assert_eq!(next.units[&b].fortify, 0);
        assert_eq!(next.units[&a].hp, 100 - damage_to_attacker);
    }

    #[test]
    fn hostile_claimants_meet_over_a_third_partys_settler() {
        for rival in [1, 255] {
            let mut s = game(&[0, 1, 2]);
            let target = hex(5, 4);
            let settler = unit(&mut s, 2, UnitKind::Settler, target);
            let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
            let b = unit(&mut s, rival, UnitKind::Spearman, hex(6, 4));
            s.units.get_mut(&b).unwrap().hp = 1;
            goto(&mut s, a, target);
            goto(&mut s, b, target);
            let (next, events) = resolve_units(&s, &no_orders());
            assert_eq!(unit_battles(&events).len(), 1, "rival {rival}");
            assert!(matches!(
                unit_battles(&events)[0],
                Event::Battle { meeting: true, .. }
            ));
            assert_eq!(pos(&next, a), target);
            assert_eq!(next.units[&settler].owner, PlayerId(0));
            assert_eq!(
                events
                    .iter()
                    .filter(
                        |e| matches!(e, Event::SettlerCaptured { unit, .. } if *unit == settler)
                    )
                    .count(),
                1
            );
        }
    }

    #[test]
    fn zero_hp_city_is_captured_when_garrison_leaves_three_claimants() {
        for (garrison_hp, mongol_garrison) in [(28, false), (100, false), (28, true), (100, true)] {
            let mut s = game(&[0, 1]);
            if mongol_garrison {
                // The designer's 8.9.21 game, turn 44: Shangdu at 0 HP, its Mongol garrison walking out.
                s.player_mut(PlayerId(1)).faction = Faction::Mongols;
            }
            let target = hex(5, 4);
            let c = city(&mut s, 1, target, 3);
            s.cities.get_mut(&c).unwrap().hp = 0;
            let g = unit(&mut s, 1, UnitKind::Spearman, target);
            s.units.get_mut(&g).unwrap().hp = garrison_hp;
            goto(&mut s, g, hex(6, 4));
            let claimants: Vec<_> = [2, 3, 4]
                .map(|dir| {
                    let u = unit(&mut s, 0, UnitKind::Spearman, target.neighbor(dir));
                    goto(&mut s, u, target);
                    u
                })
                .to_vec();
            let (next, events) = resolve_units(&s, &no_orders());
            assert_eq!(
                next.cities[&c].owner,
                PlayerId(0),
                "garrison health {garrison_hp}, Mongols {mongol_garrison}: {events:?}"
            );
            assert_eq!(next.units.contains_key(&g), garrison_hp == 100);
            if garrison_hp == 100 {
                assert_eq!(pos(&next, g), hex(6, 4));
            }
            assert_eq!(
                claimants
                    .iter()
                    .filter(|u| pos(&next, **u) == target)
                    .count(),
                1
            );
            assert_eq!(
                events
                    .iter()
                    .filter(|e| matches!(e, Event::CityCaptured { city, .. } if *city == c))
                    .count(),
                1
            );
        }
    }

    #[test]
    fn blocked_reserve_does_not_fight_through_an_occupied_tile() {
        let mut s = game(&[0, 1]);
        let target = hex(4, 4);
        let garrison = unit(&mut s, 0, UnitKind::Spearman, target);
        let reserve = unit(&mut s, 0, UnitKind::Spearman, hex(5, 4));
        let attacker = unit(&mut s, 1, UnitKind::Spearman, hex(3, 4));
        goto(&mut s, reserve, target);
        goto(&mut s, attacker, target);

        let (next, events) = resolve_units(&s, &no_orders());
        let fights = battles(&events);
        assert_eq!(
            fights.len(),
            1,
            "only the garrison defends the occupied tile"
        );
        assert!(matches!(fights[0], Event::Battle { meeting: false, .. }));
        // "From where?": the melee attacker struck from its own tile, next to the target.
        assert!(
            matches!(fights[0], Event::Battle { at, attacker_at: Some(from), .. }
            if at == target && from == hex(3, 4))
        );
        assert!(next.units[&garrison].hp < 100);
        assert_eq!(next.units[&reserve].hp, 100);
        assert_eq!(pos(&next, reserve), hex(5, 4));
    }

    #[test]
    fn hostile_swap_is_one_meeting_and_survivor_advances() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&b).unwrap().hp = 10;
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(3, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        let bs = battles(&events);
        assert_eq!(bs.len(), 1);
        assert!(matches!(bs[0], Event::Battle { meeting: true, .. }));
        assert!(!next.units.contains_key(&b));
        assert_eq!(pos(&next, a), hex(4, 4), "unique survivor advances");
        assert_eq!(next.units[&a].moves_left, 0, "attacking ends movement");
    }

    #[test]
    fn g21_a_unit_attacked_while_leaving_takes_a_parting_hit_then_completes_its_step() {
        let mut s = game(&[0, 1]);
        set_terrain(&mut s, hex(4, 4), Terrain::Hills);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&b).unwrap().fortify = 6;
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(6, 4));
        // b's route east is free; a attacks b's tile as b steps away.
        let (next, events) = resolve_units(&s, &no_orders());
        let bs = battles(&events);
        assert_eq!(bs.len(), 1);
        let Event::Battle {
            meeting,
            defender_strength,
            attacker_roll,
            damage_to_defender,
            defender_leaving,
            at,
            ..
        } = &bs[0]
        else {
            unreachable!()
        };
        assert!(!meeting && *defender_leaving);
        assert_eq!(*at, hex(4, 4), "hit where it stood");
        // Caught leaving: terrain (+5 hills) still counts, fortification (+6) does not.
        assert_eq!(defender_strength.total, 25);
        assert_eq!(*damage_to_defender, combat::damage(20, 25, *attacker_roll));
        assert_ne!(pos(&next, b), hex(4, 4), "not pinned: it got away");
        assert!(pos(&next, b).distance(hex(6, 4)) < hex(4, 4).distance(hex(6, 4)));
        assert_eq!(
            pos(&next, a),
            hex(4, 4),
            "the winner takes the vacated tile"
        );
        assert_eq!(next.units[&a].moves_left, 0, "it fought: no moves left");
        assert!(!events.iter().any(|e| matches!(
            e,
            Event::MoveBlocked { unit, .. } if *unit == b
        )));
        assert_eq!(next.units[&a].goto, None, "one attack per order (G18)");
    }

    #[test]
    fn a_swap_is_still_a_meeting_and_both_survivors_stay() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(3, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(
            battles(&events)
                .iter()
                .all(|e| matches!(e, Event::Battle { meeting: true, .. }))
        );
        if next.units.contains_key(&a) && next.units.contains_key(&b) {
            assert_eq!((pos(&next, a), pos(&next, b)), (hex(3, 4), hex(4, 4)));
        }
    }

    #[test]
    fn an_attacker_holds_its_tile_when_the_defenders_retreat_is_blocked() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        // b tries to step onto a parked friend of its own: the step fails, so b stays.
        let c = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(5, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, b), hex(4, 4), "its retreat was blocked");
        assert_eq!(pos(&next, c), hex(5, 4));
        assert_eq!(
            pos(&next, a),
            hex(3, 4),
            "the tile is still held: no advance"
        );
    }

    #[test]
    fn g21_a_parting_hit_that_kills_lets_the_attacker_overrun_the_tile() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Archer, hex(4, 4));
        s.units.get_mut(&b).unwrap().hp = 5;
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, b, hex(6, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&b));
        assert_eq!(pos(&next, a), hex(4, 4), "overran the vacated tile");
    }

    #[test]
    fn g21_a_stationary_defender_keeps_fortification() {
        let mut s = game(&[0, 1]);
        set_terrain(&mut s, hex(4, 4), Terrain::Hills);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&b).unwrap().fortify = 6;
        goto(&mut s, a, hex(4, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        let Event::Battle {
            defender_strength,
            defender_leaving,
            ..
        } = &battles(&events)[0]
        else {
            unreachable!()
        };
        assert!(!defender_leaving);
        assert_eq!(defender_strength.total, 31, "terrain +5 and fortify +6");
        assert_eq!(pos(&next, b), hex(4, 4));
        assert_eq!(
            next.units[&b].fortify, 6,
            "defending does not clear fortify"
        );
    }

    #[test]
    fn three_way_contest_every_hostile_pair_fights_once() {
        let mut s = game(&[0, 1, 2]);
        let t = hex(5, 5);
        let a = unit(&mut s, 0, UnitKind::Spearman, t.neighbor(0));
        let b = unit(&mut s, 1, UnitKind::Spearman, t.neighbor(2));
        let c = unit(&mut s, 2, UnitKind::Spearman, t.neighbor(4));
        for u in [a, b, c] {
            goto(&mut s, u, t);
        }
        let (next, events) = resolve_units(&s, &no_orders());
        let bs = battles(&events);
        assert_eq!(bs.len(), 3);
        assert!(
            bs.iter()
                .all(|e| matches!(e, Event::Battle { meeting: true, .. }))
        );
        for u in [a, b, c] {
            assert_ne!(pos(&next, u), t, "several survivors: nobody advances");
        }
    }

    #[test]
    fn attack_kills_defender_and_attacker_advances() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Scout, hex(4, 4));
        s.units.get_mut(&b).unwrap().hp = 5;
        goto(&mut s, a, hex(4, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&b));
        assert_eq!(pos(&next, a), hex(4, 4));
        assert_eq!(next.units[&a].moves_left, 0, "attacking ends movement");
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::UnitDestroyed { unit, .. } if *unit == b))
        );
    }

    #[test]
    fn simultaneous_mutual_kill() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        let b = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        s.units.get_mut(&a).unwrap().hp = 1;
        s.units.get_mut(&b).unwrap().hp = 1;
        goto(&mut s, a, hex(4, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&a) && !next.units.contains_key(&b));
    }

    fn city_defender(e: &Event) -> Option<CityId> {
        match e {
            Event::Battle {
                defender: crate::events::Defender::City { city, .. },
                ..
            } => Some(*city),
            _ => None,
        }
    }

    #[test]
    fn a_city_with_hp_takes_the_melee_then_overflows_into_its_garrison() {
        // The city defends the hit, then excess damage reaches the garrison. It still holds
        // if the overflow does not kill it.
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        s.units.get_mut(&g).unwrap().fortify = 6;
        s.cities.get_mut(&c).unwrap().hp = 5;
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(5, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        // An unwalled city does not fire (city strike needs Walls): only the melee happens.
        let bs = unit_battles(&events);
        assert_eq!(battles(&events).len(), 1);
        assert_eq!(city_defender(&bs[0]), Some(c));
        let Event::Battle {
            defender_strength,
            damage_to_attacker,
            ..
        } = &bs[0]
        else {
            unreachable!()
        };
        assert_eq!(
            defender_strength.total, 7,
            "city 10 + 2 x 3 population - 9 wounded; the garrison adds nothing"
        );
        assert!(*damage_to_attacker > 0, "the city retaliates");
        assert!(next.units[&g].hp > 0 && next.units[&g].hp < 100);
        assert_eq!(next.units[&g].fortify, 6, "the garrison did not fight");
        assert_eq!(next.cities[&c].hp, 0);
        assert_eq!(
            next.cities[&c].owner,
            PlayerId(1),
            "the garrison still holds"
        );
        assert_eq!(pos(&next, a), hex(4, 4));
    }

    #[test]
    fn a_fallen_city_s_garrison_fights_and_its_defeat_captures_the_city() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        s.cities.get_mut(&c).unwrap().hp = 0;
        let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        let civ = unit(&mut s, 1, UnitKind::Settler, hex(5, 4));
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(5, 4));
        // A healthy garrison survives one attack: no capture.
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(matches!(&unit_battles(&events)[0],
            Event::Battle { defender: crate::events::Defender::Unit { unit, .. }, .. } if *unit == g));
        assert!(next.units[&g].hp < 100);
        assert_eq!(next.cities[&c].owner, PlayerId(1));
        assert_eq!(pos(&next, a), hex(4, 4));
        // A garrison the attack destroys: the attacker enters, captures the city and the
        // civilian, and the Swiss bounty is paid as for any capture.
        s.units.get_mut(&g).unwrap().hp = 1;
        s.players[1].gold = 90;
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(!next.units.contains_key(&g));
        assert_eq!(next.cities[&c].owner, PlayerId(0));
        assert_eq!(pos(&next, a), hex(5, 4));
        assert_eq!(next.units[&civ].owner, PlayerId(0));
        assert_eq!(
            next.player(PlayerId(0)).gold,
            90,
            "the sole city's whole treasury"
        );
        assert!(events.iter().any(|e| matches!(
            e,
            Event::CityCaptured {
                bounty: Some(90),
                ..
            }
        )));
        assert_eq!(
            next.cities[&c].resistance,
            data::CAPTURE_RESISTANCE_TURNS,
            "resistance as for any capture"
        );
        // A Celts attacker razes a non-capital city instead.
        s.players[0].faction = Faction::Celts;
        s.cities.get_mut(&c).unwrap().original_capital = false;
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(!next.cities.contains_key(&c));
        assert!(events.iter().any(|e| matches!(e, Event::CityRazed { .. })));
    }

    #[test]
    fn ranged_fire_breaks_the_city_and_kills_garrison_then_melee_captures() {
        // Phase order: ranged overflow kills the garrison, then the first movement round's
        // melee attacker enters the emptied city.
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        s.cities.get_mut(&c).unwrap().hp = 10;
        let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        s.units.get_mut(&g).unwrap().hp = 1;
        let r = unit(&mut s, 0, UnitKind::Archer, hex(3, 4));
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(5, 4));
        let os = orders(
            0,
            vec![Order::RangedAttack {
                unit: r,
                target: hex(5, 4),
            }],
        );
        let (next, events) = resolve_units(&s, &os);
        let bs = unit_battles(&events);
        assert_eq!(city_defender(&bs[0]), Some(c), "the shot hits the city");
        assert_eq!(bs.len(), 1);
        assert!(!next.units.contains_key(&g));
        assert_eq!(next.cities[&c].owner, PlayerId(0));
        assert_eq!(pos(&next, a), hex(5, 4));
    }

    #[test]
    fn a_garrison_leaving_a_city_with_hp_is_not_hit_on_the_way_out() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, g, hex(6, 4));
        goto(&mut s, a, hex(5, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(city_defender(&unit_battles(&events)[0]), Some(c));
        assert_eq!(next.units[&g].hp, 100);
        assert_eq!(pos(&next, g), hex(6, 4));
        assert!(next.cities[&c].hp < data::CITY_HP);
        assert_eq!(
            pos(&next, a),
            hex(4, 4),
            "a city with health left is not entered"
        );
        // At 0 HP the leaving garrison is the defender instead and takes a parting hit (G21).
        s.cities.get_mut(&c).unwrap().hp = 0;
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(matches!(&unit_battles(&events)[0],
            Event::Battle { defender_leaving: true, defender: crate::events::Defender::Unit { unit, .. }, .. } if *unit == g));
        assert!(next.units[&g].hp < 100);
    }

    #[test]
    fn a_garrison_leaving_a_breaking_city_takes_no_overflow() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        s.cities.get_mut(&c).unwrap().hp = 1;
        let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, g, hex(6, 4));
        goto(&mut s, a, hex(5, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert_eq!(next.cities[&c].hp, 0);
        assert_eq!(
            next.units[&g].hp, 100,
            "the garrison stepped out before overflow"
        );
        assert_eq!(pos(&next, g), hex(6, 4));
        // Staying put, the same hit overflows into it.
        s.units.get_mut(&g).unwrap().goto = None;
        let (next, _) = resolve_units(&s, &no_orders());
        assert!(next.units[&g].hp < 100);
    }

    #[test]
    fn a_pursuer_stops_beside_a_city_that_shields_its_quarry() {
        let mut s = game(&[0, 1]);
        city(&mut s, 1, hex(5, 4), 3);
        let g = unit(&mut s, 1, UnitKind::Spearman, hex(5, 4));
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(5, 4));
        s.units.get_mut(&a).unwrap().attack_target = Some(g);
        let (next, events) = resolve_units(&s, &no_orders());
        assert!(unit_battles(&events).is_empty());
        assert_eq!(next.units[&g].hp, 100);
        assert_eq!(pos(&next, a), hex(4, 4));
    }

    #[test]
    fn a_barbarian_at_an_empty_zero_hp_city_besieges_it_and_never_takes_it() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        s.cities.get_mut(&c).unwrap().hp = 0;
        for kind in [UnitKind::Spearman, UnitKind::Pikeman] {
            let mut s = s.clone();
            let b = unit(&mut s, PlayerId::BARBARIAN.0, kind, hex(4, 4));
            goto(&mut s, b, hex(5, 4));
            let (next, events) = resolve_units(&s, &no_orders());
            assert_eq!(next.cities[&c].owner, PlayerId(1));
            assert_ne!(pos(&next, b), hex(5, 4));
            assert!(
                !events
                    .iter()
                    .any(|e| matches!(e, Event::CityCaptured { .. }))
            );
        }
        // The capture itself refuses a barbarian captor rather than panicking on its missing
        // player record.
        let mut events = Vec::new();
        battle::capture_city(&mut s, c, PlayerId::BARBARIAN, &mut events);
        assert_eq!(s.cities[&c].owner, PlayerId(1));
        assert!(events.is_empty());
    }

    #[test]
    fn melee_attacker_captures_city_at_zero_hp() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        s.cities.get_mut(&c).unwrap().hp = 5;
        let civ = unit(&mut s, 1, UnitKind::Settler, hex(5, 4));
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(5, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        let city = &next.cities[&c];
        assert_eq!(city.owner, PlayerId(0));
        assert_eq!(city.hp, 0);
        assert_eq!(city.population, 1);
        assert_eq!(city.resistance, data::CAPTURE_RESISTANCE_TURNS);
        assert!(!city.is_capital);
        assert_eq!(pos(&next, a), hex(5, 4));
        let captive = next
            .units
            .get(&civ)
            .expect("the city's civilian is captured");
        assert_eq!(captive.owner, PlayerId(0));
        assert_eq!(captive.moves_left, 0);
        assert_eq!(captive.pos, hex(5, 4));
        assert!(events.iter().any(|e| matches!(
            e, Event::SettlerCaptured { unit, from: PlayerId(1), to: PlayerId(0), .. }
                if *unit == civ
        )));
        assert_eq!(next.map.get(hex(5, 5)).unwrap().owner, Some(PlayerId(0)));
        // City melee defense damages the attacker.
        let Event::Battle {
            damage_to_attacker, ..
        } = &unit_battles(&events)[0]
        else {
            unreachable!()
        };
        assert!(*damage_to_attacker > 0);
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::CityCaptured { .. }))
        );
    }

    #[test]
    fn city_not_at_zero_is_not_entered() {
        let mut s = game(&[0, 1]);
        let c = city(&mut s, 1, hex(5, 4), 3);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, a, hex(5, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert!(next.cities[&c].hp < data::CITY_HP);
        assert_eq!(next.cities[&c].owner, PlayerId(1));
        assert_eq!(pos(&next, a), hex(4, 4));
    }

    #[test]
    fn military_entering_a_settler_tile_captures_it() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Scout, hex(3, 4));
        let st = unit(&mut s, 1, UnitKind::Settler, hex(4, 4));
        goto(&mut s, a, hex(4, 4));
        goto(&mut s, st, hex(8, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        let captured = &next.units[&st];
        assert_eq!(captured.owner, PlayerId(0));
        assert_eq!(captured.pos, hex(4, 4), "pinned, then captured");
        assert_eq!(captured.moves_left, 0);
        assert_eq!(captured.goto, None);
        assert_eq!(pos(&next, a), hex(4, 4));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::SettlerCaptured { .. }))
        );
        assert!(battles(&events).is_empty());
    }

    #[test]
    fn military_captures_a_moving_hostile_mongol_settler() {
        let mut s = game(&[0, 1]);
        s.players[1].faction = Faction::Mongols;
        let attacker = unit(&mut s, 0, UnitKind::Scout, hex(3, 4));
        let settler = unit(&mut s, 1, UnitKind::Settler, hex(4, 4));
        goto(&mut s, attacker, hex(4, 4));
        goto(&mut s, settler, hex(8, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, attacker), hex(4, 4));
        assert_eq!(next.units[&settler].owner, PlayerId(0));
        assert_eq!(pos(&next, settler), hex(4, 4));
        assert_eq!(next.units[&settler].goto, None);
        assert!(events.iter().any(|e| matches!(e,
            Event::SettlerCaptured { unit, from: PlayerId(1), to: PlayerId(0), .. } if *unit == settler
        )));
    }

    #[test]
    fn explicit_settler_capture_spends_a_scouts_remaining_movement() {
        let mut s = game(&[0, 1]);
        let scout = unit(&mut s, 0, UnitKind::Scout, hex(3, 4));
        let first = unit(&mut s, 1, UnitKind::Settler, hex(4, 4));
        let second = unit(&mut s, 1, UnitKind::Settler, hex(5, 4));
        goto(&mut s, scout, hex(4, 4));

        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, scout), hex(4, 4));
        assert_eq!(next.units[&scout].moves_left, 0);
        assert_eq!(next.units[&scout].goto, None);
        assert_eq!(next.units[&first].owner, PlayerId(0));
        assert_eq!(next.units[&first].moves_left, 0);
        assert_eq!(next.units[&second].owner, PlayerId(1));
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, Event::SettlerCaptured { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn civilians_are_blocked_by_enemies() {
        let mut s = game(&[0, 1]);
        let st = unit(&mut s, 0, UnitKind::Settler, hex(3, 4));
        let _e = unit(&mut s, 1, UnitKind::Spearman, hex(4, 4));
        goto(&mut s, st, hex(4, 4));
        let (next, events) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&next, st), hex(3, 4));
        assert!(
            events
                .iter()
                .any(|e| matches!(e, Event::MoveBlocked { .. }))
        );
    }

    #[test]
    fn pathing_routes_around_parked_friends() {
        let mut s = game(&[0, 1]);
        let a = unit(&mut s, 0, UnitKind::Spearman, hex(2, 4));
        let _parked = unit(&mut s, 0, UnitKind::Spearman, hex(3, 4));
        goto(&mut s, a, hex(4, 4));
        let (next, _) = resolve_units(&s, &no_orders());
        assert_ne!(pos(&next, a), hex(2, 4));
        assert_ne!(pos(&next, a), hex(3, 4));
    }

    #[test]
    fn a_move_blocked_two_turns_by_a_peaceful_unit_stops_and_asks_for_orders() {
        let mut s = game(&[0, 1]);
        s.diplomacy.as_mut().unwrap().relations[0].state = crate::diplomacy::RelationState::Peace;
        let a = unit(&mut s, 0, UnitKind::Pikeman, hex(2, 4));
        let _scout = unit(&mut s, 1, UnitKind::Scout, hex(3, 4));
        goto(&mut s, a, hex(3, 4));
        let (s1, e1) = resolve_units(&s, &no_orders());
        assert_eq!(pos(&s1, a), hex(2, 4));
        assert_eq!(
            s1.units[&a].goto,
            Some(hex(3, 4)),
            "one blocked turn keeps the order"
        );
        assert!(!s1.units[&a].needs_orders);
        assert!(!e1.iter().any(|e| matches!(e, Event::MoveBlocked { reason, .. } if reason.starts_with(MOVE_STOPPED_PREFIX))));
        // Save/load between the turns keeps the count.
        let s1: GameState = serde_json::from_str(&serde_json::to_string(&s1).unwrap()).unwrap();
        let (s2, e2) = resolve_units(&s1, &no_orders());
        let u = &s2.units[&a];
        assert_eq!(
            (u.goto, u.needs_orders, u.blocked_turns),
            (None, true, 0),
            "the move stops and asks for orders"
        );
        let (col, row) = hex(3, 4).to_offset();
        let want = format!("{MOVE_STOPPED_PREFIX}blocked by P1's Scout at {col},{row}");
        assert!(
            e2.iter().any(|e| matches!(e, Event::MoveBlocked { unit, reason, .. } if *unit == a && *reason == want)),
            "{e2:?}"
        );
        // A unit that makes progress never accumulates blocked turns.
        let mut t = game(&[0, 1]);
        let b = unit(&mut t, 0, UnitKind::Pikeman, hex(1, 4));
        goto(&mut t, b, hex(8, 4));
        let (t1, _) = resolve_units(&t, &no_orders());
        assert_eq!(
            (t1.units[&b].blocked_turns, t1.units[&b].needs_orders),
            (0, false)
        );
        assert!(
            !serde_json::to_string(&t1.units[&b])
                .unwrap()
                .contains("blocked_turns")
        );
    }

    #[test]
    fn arena_route_cache_invalidates_on_dynamic_and_static_changes() {
        let mut cache = ArenaRouteCache::new();
        let tile_info = vec![1u16 << TILE_COST_SHIFT; 16];
        cache.sync_static(4, 4, false, &tile_info);

        let key = 0x0003_0002_0000_0501u64;
        let mut dyn_flags = [BIT_OPEN; 16];
        let mut read_mask = [0u64; 4];
        read_mask[0] = (1u64 << 2) | (1u64 << 3);
        let route = Some(vec![hex(2, 0), hex(3, 0)]);
        cache.insert(key, read_mask, &dyn_flags, route.clone());

        // Same read-set dynamic flags hit; unrelated tile change still hits.
        assert_eq!(cache.lookup(key, &dyn_flags), Some(route.clone()));
        dyn_flags[9] |= BIT_AVOID;
        assert_eq!(cache.lookup(key, &dyn_flags), Some(route.clone()));

        // Dynamic change on a read tile misses (including soft reservation bit).
        dyn_flags[2] |= ROUTE_BIT_SOFT;
        assert_eq!(cache.lookup(key, &dyn_flags), None);
        dyn_flags[2] &= !ROUTE_BIT_SOFT;
        assert_eq!(cache.lookup(key, &dyn_flags), Some(route.clone()));
        dyn_flags[3] |= BIT_AVOID;
        assert_eq!(cache.lookup(key, &dyn_flags), None);
        dyn_flags[3] &= !BIT_AVOID;
        assert_eq!(cache.lookup(key, &dyn_flags), Some(route));

        // Static tile_info change clears cached entries.
        let mut changed_info = tile_info;
        changed_info[2] |= TILE_OCEAN;
        cache.sync_static(4, 4, false, &changed_info);
        assert_eq!(cache.lookup(key, &dyn_flags), None);
    }
}

#[cfg(test)]
#[path = "movement_contention_tests.rs"]
mod contention_tests;

#[cfg(test)]
#[path = "attack_detour_tests.rs"]
mod attack_detour_tests;

#[cfg(test)]
#[path = "pursuit_tests.rs"]
mod pursuit_tests;

#[cfg(test)]
#[path = "friendly_route_tests.rs"]
mod friendly_route_tests;

#[cfg(test)]
#[path = "reinforcement_tests.rs"]
mod reinforcement_tests;
#[cfg(test)]
#[path = "rival_assault_tests.rs"]
mod rival_assault_tests;

#[cfg(test)]
#[path = "capture_orders_tests.rs"]
mod capture_orders_tests;

#[cfg(test)]
#[path = "held_shot_tests.rs"]
mod held_shot_tests;

#[cfg(test)]
#[path = "peaceful_contest_tests.rs"]
mod peaceful_contest_tests;

#[cfg(test)]
#[path = "ranged_capture_tests.rs"]
mod ranged_capture_tests;

#[cfg(test)]
#[path = "standby_tests.rs"]
mod standby_tests;

#[cfg(test)]
#[path = "alpine_movement_tests.rs"]
mod alpine_movement_tests;
